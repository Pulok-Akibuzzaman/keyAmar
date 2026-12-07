//! Pure-Rust X11 Dynamic Island floating toolbar for Linux (`keymy-ibus`, `fcitx5-keymy`, and standalone).
//! Mirrors the Windows Dynamic Island UX using local X11 (`AF_UNIX`) + D-Bus StatusNotifierItem.
//! Zero runtime network calls.

pub mod clipboard;
pub mod render;
pub mod state;
pub mod tray;

use clipboard::{handle_selection_request, run_clipboard_tool, ClipboardAtoms, ClipboardTool};
use keymy_core::PrivacyGuard;
use render::{build_rounded_mask_bits, IslandFrame, IslandRenderer, RectBox};
use state::{
    build_expanded_buttons, config_file_path, detect_backend, file_mtime, live_state_file_path,
    load_live_state, load_settings, runtime_socket_path, save_settings, sync_ime_backend,
    IslandCommand, LiveState, SharedSettings, COMPACT_HEIGHT, COMPACT_WIDTH,
    EXPANDED_HEIGHT, EXPANDED_WIDTH, PEEK_HEIGHT, PEEK_WIDTH,
};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};
use tray::{spawn_tray_listener, TrayAction};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::shape::{ConnectionExt as ShapeExt, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt, CreateGCAux,
    CreateWindowAux, EventMask, ImageFormat, ImageOrder, PropMode, StackMode, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;

const _PRIVACY_TOKEN: keymy_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcAction {
    Show,
    Hide,
    Toggle,
    Quit,
}

/// Sends an IPC control message to an already-running `keymy-island` instance.
pub fn send_ipc_command(cmd: &str) -> bool {
    let sock = runtime_socket_path();
    if let Ok(mut stream) = UnixStream::connect(&sock) {
        let _ = stream.write_all(cmd.as_bytes());
        return true;
    }
    false
}

fn start_ipc_listener(tx: mpsc::Sender<IpcAction>) -> bool {
    let sock = runtime_socket_path();
    if UnixStream::connect(&sock).is_ok() {
        return false; // Another instance is already active.
    }
    let _ = std::fs::remove_file(&sock);
    let Ok(listener) = UnixListener::bind(&sock) else {
        return true;
    };
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 64];
            if let Ok(n) = stream.read(&mut buf) {
                let msg = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
                let action = match msg {
                    "SHOW" => Some(IpcAction::Show),
                    "HIDE" => Some(IpcAction::Hide),
                    "TOGGLE" => Some(IpcAction::Toggle),
                    "QUIT" => Some(IpcAction::Quit),
                    _ => None,
                };
                if let Some(a) = action {
                    let _ = tx.send(a);
                }
            }
        }
    });
    true
}

struct MonitorBounds {
    x: i32,
    y: i32,
    width: i32,
}

fn query_primary_monitor(conn: &RustConnection, root: Window, fallback_w: i32) -> MonitorBounds {
    let mut bounds = MonitorBounds {
        x: 0,
        y: 0,
        width: fallback_w.max(640),
    };

    if let Ok(cookie) = conn.randr_get_monitors(root, true) {
        if let Ok(reply) = cookie.reply() {
            if let Some(mon) = reply
                .monitors
                .iter()
                .find(|m| m.primary)
                .or_else(|| reply.monitors.first())
            {
                bounds.x = mon.x as i32;
                bounds.y = mon.y as i32;
                bounds.width = (mon.width as i32).max(640);
            }
        }
    }

    // Respect top desktop panel (e.g. top-docked XFCE/GNOME panel) if _NET_WORKAREA pushes y > mon.y.
    if let Ok(Ok(atom)) = conn
        .intern_atom(false, b"_NET_WORKAREA")
        .map(|c| c.reply())
    {
        if let Ok(Ok(prop)) = conn
            .get_property(false, root, atom.atom, AtomEnum::CARDINAL, 0, 4)
            .map(|c| c.reply())
        {
            if let Some(mut vals) = prop.value32() {
                let _wx = vals.next();
                if let Some(wy) = vals.next() {
                    let wy_i = wy as i32;
                    if wy_i > bounds.y && wy_i < 120 {
                        bounds.y = wy_i;
                    }
                }
            }
        }
    }

    bounds
}

fn apply_dock_hints(conn: &RustConnection, win: Window) {
    let intern = |name: &[u8]| -> Option<u32> {
        conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom)
    };
    if let (Some(wm_type), Some(dock)) = (
        intern(b"_NET_WM_WINDOW_TYPE"),
        intern(b"_NET_WM_WINDOW_TYPE_DOCK"),
    ) {
        let _ = conn.change_property32(PropMode::REPLACE, win, wm_type, AtomEnum::ATOM, &[dock]);
    }
    if let Some(wm_state) = intern(b"_NET_WM_STATE") {
        let states: Vec<u32> = [
            b"_NET_WM_STATE_ABOVE".as_slice(),
            b"_NET_WM_STATE_STICKY".as_slice(),
            b"_NET_WM_STATE_SKIP_TASKBAR".as_slice(),
            b"_NET_WM_STATE_SKIP_PAGER".as_slice(),
        ]
        .into_iter()
        .filter_map(intern)
        .collect();
        if !states.is_empty() {
            let _ =
                conn.change_property32(PropMode::REPLACE, win, wm_state, AtomEnum::ATOM, &states);
        }
    }
    let _ = conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"keymy-island\0KeyMyIsland\0",
    );
    let _ = conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"keyAmar Dynamic Island",
    );
}

fn push_shape_mask(conn: &RustConnection, win: Window, w: i32, h: i32, radius: i32) {
    let setup = conn.setup();
    let pad_bits = usize::from(setup.bitmap_format_scanline_pad).max(8);
    let msb_first = setup.bitmap_format_bit_order == ImageOrder::MSB_FIRST;
    let bits = build_rounded_mask_bits(w, h, radius, pad_bits, msb_first);
    let Ok(pixmap) = conn.generate_id() else {
        return;
    };
    let Ok(gc) = conn.generate_id() else {
        return;
    };
    if conn
        .create_pixmap(1, pixmap, win, w.max(1) as u16, h.max(1) as u16)
        .is_err()
    {
        return;
    }
    let _ = conn.create_gc(gc, pixmap, &CreateGCAux::new().foreground(1).background(0));
    let _ = conn.put_image(
        ImageFormat::XY_BITMAP,
        pixmap,
        gc,
        w.max(1) as u16,
        h.max(1) as u16,
        0,
        0,
        0,
        1,
        &bits,
    );
    let _ = conn.shape_mask(SO::SET, SK::BOUNDING, win, 0, 0, pixmap);
    let _ = conn.free_gc(gc);
    let _ = conn.free_pixmap(pixmap);
}

fn upload_bgra(
    conn: &RustConnection,
    drawable: u32,
    gc: u32,
    depth: u8,
    w: i32,
    h: i32,
    bgra: &[u8],
) {
    let w_u16 = w.max(1) as u16;
    let h_u16 = h.max(1) as u16;
    let row_bytes = (w_u16 as usize) * 4;
    let max_req = conn.maximum_request_bytes().saturating_sub(256).max(65536);
    let max_rows = (max_req / row_bytes.max(1)).max(1).min(h_u16 as usize);
    let mut y = 0usize;
    while y < h_u16 as usize {
        let rows = (h_u16 as usize - y).min(max_rows);
        let start = y * row_bytes;
        let end = start + rows * row_bytes;
        if end <= bgra.len() {
            let _ = conn.put_image(
                ImageFormat::Z_PIXMAP,
                drawable,
                gc,
                w_u16,
                rows as u16,
                0,
                y as i16,
                0,
                depth,
                &bgra[start..end],
            );
        }
        y += rows;
    }
}

/// Atomically updates the window's backing pixmap, geometry, and rounded shape mask
/// so resizing during 60 FPS animations produces zero flicker or blank frames.
fn present_frame_atomic(
    conn: &RustConnection,
    win: Window,
    depth: u8,
    rect: RectBox,
    radius: i32,
    bgra: &[u8],
    geometry_changed: bool,
) {
    let w_u16 = rect.w.max(1) as u16;
    let h_u16 = rect.h.max(1) as u16;
    if let (Ok(pixmap), Ok(pgc)) = (conn.generate_id(), conn.generate_id()) {
        if conn.create_pixmap(depth, pixmap, win, w_u16, h_u16).is_ok() {
            let _ = conn.create_gc(pgc, pixmap, &CreateGCAux::new());
            upload_bgra(conn, pixmap, pgc, depth, rect.w, rect.h, bgra);
            let _ = conn.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new().background_pixmap(pixmap),
            );
            if geometry_changed {
                let _ = conn.configure_window(
                    win,
                    &ConfigureWindowAux::new()
                        .x(rect.x)
                        .y(rect.y)
                        .width(rect.w.max(1) as u32)
                        .height(rect.h.max(1) as u32)
                        .stack_mode(StackMode::ABOVE),
                );
                push_shape_mask(conn, win, rect.w, rect.h, radius);
            }
            let _ = conn.clear_area(false, win, 0, 0, 0, 0);
            let _ = conn.free_gc(pgc);
            let _ = conn.free_pixmap(pixmap);
        }
    }
}

struct MenuItem {
    label: String,
    checked: bool,
    cmd: IslandCommand,
}

fn build_context_menu(settings: &SharedSettings, bar_visible: bool) -> Vec<MenuItem> {
    let bangla_active = !settings.english_passthrough;
    vec![
        MenuItem {
            label: if bar_visible {
                "Hide Dynamic Island".to_string()
            } else {
                "Show Dynamic Island".to_string()
            },
            checked: bar_visible,
            cmd: IslandCommand::ToggleBar,
        },
        MenuItem {
            label: "Auto-Hide Island (Top Hover)".to_string(),
            checked: settings.auto_hide,
            cmd: IslandCommand::ToggleAutoHide,
        },
        MenuItem {
            label: "Bangla Mode (F9)".to_string(),
            checked: bangla_active,
            cmd: IslandCommand::ToggleBangla,
        },
        MenuItem {
            label: "Bijoy Classic ANSI Output".to_string(),
            checked: settings.bijoy_ansi_output,
            cmd: IslandCommand::ToggleBijoyAnsi,
        },
        MenuItem {
            label: "Avro Phonetic".to_string(),
            checked: settings.active_layout == "avro-phonetic",
            cmd: IslandCommand::LayoutAvro,
        },
        MenuItem {
            label: "Bijoy Classic".to_string(),
            checked: settings.active_layout == "bijoy-classic",
            cmd: IslandCommand::LayoutBijoy,
        },
        MenuItem {
            label: "Unijoy".to_string(),
            checked: settings.active_layout == "unijoy",
            cmd: IslandCommand::LayoutUnijoy,
        },
        MenuItem {
            label: "Probhat".to_string(),
            checked: settings.active_layout == "probhat",
            cmd: IslandCommand::LayoutProbhat,
        },
        MenuItem {
            label: "National (Jatiya)".to_string(),
            checked: settings.active_layout == "national-jatiya",
            cmd: IslandCommand::LayoutNational,
        },
        MenuItem {
            label: "Dark Theme".to_string(),
            checked: settings.dark_theme,
            cmd: IslandCommand::ToggleDarkTheme,
        },
        MenuItem {
            label: "Clipboard: Unicode -> Bijoy".to_string(),
            checked: false,
            cmd: IslandCommand::ClipUniToBijoy,
        },
        MenuItem {
            label: "Clipboard: Bijoy -> Unicode".to_string(),
            checked: false,
            cmd: IslandCommand::ClipBijoyToUni,
        },
        MenuItem {
            label: "Clipboard: Spell Check".to_string(),
            checked: false,
            cmd: IslandCommand::ClipSpellcheck,
        },
        MenuItem {
            label: "Exit Dynamic Island".to_string(),
            checked: false,
            cmd: IslandCommand::Exit,
        },
    ]
}

/// Runs the Linux X11 Dynamic Island event loop (blocks until exited or `--quit` received).
pub fn run_dynamic_island() -> Result<(), Box<dyn std::error::Error>> {
    let (ipc_tx, ipc_rx) = mpsc::channel::<IpcAction>();
    if !start_ipc_listener(ipc_tx) {
        // Already running; bring it visible and exit cleanly.
        let _ = send_ipc_command("SHOW");
        return Ok(());
    }

    let (tray_tx, tray_rx) = mpsc::channel::<TrayAction>();
    spawn_tray_listener(tray_tx);

    let (conn, screen_num) = RustConnection::connect(None)?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let depth = screen.root_depth;
    let visual = screen.root_visual;

    let clip_atoms = ClipboardAtoms::intern(&conn);
    let renderer = IslandRenderer::new();

    let mut settings = load_settings();
    let mut live_state: LiveState = load_live_state();
    let mut backend = detect_backend();

    let cfg_path = config_file_path();
    let live_path = live_state_file_path();
    let mut last_cfg_mtime: Option<SystemTime> = cfg_path.as_deref().and_then(file_mtime);
    let mut last_live_mtime: Option<SystemTime> = live_path.as_deref().and_then(file_mtime);

    let mut mon = query_primary_monitor(&conn, root, screen.width_in_pixels as i32);
    let mut center_x = mon.x + mon.width / 2;
    let mut base_top = mon.y;

    let mut bar_visible = settings.show_island;
    let mut expand_progress: f32 = 0.0;
    let mut target_expand: f32 = 0.0;
    let mut visibility_progress: f32 = if settings.auto_hide { 0.0 } else { 1.0 };
    let mut unhover_ticks: u8 = 0;

    let init_w = if settings.auto_hide {
        PEEK_WIDTH
    } else {
        COMPACT_WIDTH
    };
    let init_h = if settings.auto_hide {
        PEEK_HEIGHT
    } else {
        COMPACT_HEIGHT
    };
    let init_y = if settings.auto_hide {
        base_top
    } else {
        base_top + 6
    };
    let mut cur_w = init_w;
    let mut cur_h = init_h;
    let mut cur_y = init_y;
    let mut cur_radius = 12;

    let bar_win = conn.generate_id()?;
    conn.create_window(
        depth,
        bar_win,
        root,
        (center_x - cur_w / 2) as i16,
        cur_y as i16,
        cur_w as u16,
        cur_h as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &CreateWindowAux::new()
            .background_pixel(0x0010_151B)
            .override_redirect(1)
            .event_mask(EventMask::BUTTON_PRESS),
    )?;
    apply_dock_hints(&conn, bar_win);
    push_shape_mask(&conn, bar_win, cur_w, cur_h, cur_radius);

    // Popup right-click menu window
    let menu_win = conn.generate_id()?;
    let menu_w = 246;
    let menu_row_h = 26;
    let menu_item_count = build_context_menu(&settings, bar_visible).len() as i32;
    let menu_h = 12 + menu_item_count * menu_row_h;
    conn.create_window(
        depth,
        menu_win,
        root,
        0,
        0,
        menu_w as u16,
        menu_h as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &CreateWindowAux::new()
            .background_pixel(0x0010_151B)
            .override_redirect(1)
            .event_mask(EventMask::BUTTON_PRESS),
    )?;
    let mut menu_open = false;
    let mut menu_rect = (0i32, 0i32, menu_w, menu_h);

    let _ = conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
    );

    let init_pixels = renderer.render_island(&IslandFrame {
        w: cur_w,
        h: cur_h,
        expand_progress,
        visibility_progress,
        settings: &settings,
        live: &live_state,
        backend,
        toast: None,
    });
    present_frame_atomic(
        &conn,
        bar_win,
        depth,
        RectBox {
            x: center_x - cur_w / 2,
            y: cur_y,
            w: cur_w,
            h: cur_h,
        },
        cur_radius,
        &init_pixels,
        true,
    );

    if bar_visible {
        conn.map_window(bar_win)?;
        let _ = conn.configure_window(
            bar_win,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
    }
    conn.flush()?;

    let mut owned_clipboard: Option<String> = None;
    let mut toast: Option<(String, Instant)> = None;
    let mut needs_repaint = false;
    let mut tick_count: u64 = 0;

    let open_menu_at = |conn: &RustConnection,
                        px: i32,
                        py: i32,
                        mon: &MonitorBounds,
                        base_top: i32,
                        menu_open: &mut bool,
                        menu_rect: &mut (i32, i32, i32, i32),
                        settings: &SharedSettings,
                        bar_visible: bool| {
        let items = build_context_menu(settings, bar_visible);
        let h = 12 + (items.len() as i32) * menu_row_h;
        let mx = px.min((mon.x + mon.width - menu_w - 8).max(mon.x)).max(mon.x);
        let my = py.max(base_top + 4);
        let refs: Vec<(&str, bool)> = items.iter().map(|i| (i.label.as_str(), i.checked)).collect();
        let px_buf = renderer.render_menu(menu_w, menu_row_h, &refs, settings.dark_theme);
        present_frame_atomic(
            conn,
            menu_win,
            depth,
            RectBox {
                x: mx,
                y: my,
                w: menu_w,
                h,
            },
            8,
            &px_buf,
            true,
        );
        let _ = conn.map_window(menu_win);
        let _ = conn.flush();
        *menu_open = true;
        *menu_rect = (mx, my, menu_w, h);
    };

    let mut running = true;
    while running {
        tick_count = tick_count.wrapping_add(1);

        // Expire toast banner after 3 seconds.
        if let Some((_, until)) = &toast {
            if Instant::now() >= *until {
                toast = None;
                needs_repaint = true;
            }
        }

        // Periodically check shared config & live state mtimes + backend availability (~240ms).
        if tick_count % 15 == 0 {
            if let Some(ref p) = cfg_path {
                let mt = file_mtime(p);
                if mt != last_cfg_mtime {
                    last_cfg_mtime = mt;
                    settings = load_settings();
                    needs_repaint = true;
                }
            }
            if let Some(ref p) = live_path {
                let mt = file_mtime(p);
                if mt != last_live_mtime {
                    last_live_mtime = mt;
                    live_state = load_live_state();
                    needs_repaint = true;
                }
            }
        }
        if tick_count % 120 == 0 {
            let b = detect_backend();
            if b != backend {
                backend = b;
                needs_repaint = true;
            }
        }

        // Handle IPC messages (from --show/--toggle/--quit CLI invocations)
        while let Ok(action) = ipc_rx.try_recv() {
            match action {
                IpcAction::Show => {
                    bar_visible = true;
                    settings.show_island = true;
                    save_settings(&settings);
                    let _ = conn.map_window(bar_win);
                    let _ = conn.configure_window(
                        bar_win,
                        &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                    );
                    needs_repaint = true;
                }
                IpcAction::Hide => {
                    bar_visible = false;
                    settings.show_island = false;
                    save_settings(&settings);
                    let _ = conn.unmap_window(bar_win);
                }
                IpcAction::Toggle => {
                    bar_visible = !bar_visible;
                    settings.show_island = bar_visible;
                    save_settings(&settings);
                    if bar_visible {
                        let _ = conn.map_window(bar_win);
                        let _ = conn.configure_window(
                            bar_win,
                            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                        );
                        needs_repaint = true;
                    } else {
                        let _ = conn.unmap_window(bar_win);
                    }
                }
                IpcAction::Quit => running = false,
            }
        }

        // Handle tray icon actions
        while let Ok(t) = tray_rx.try_recv() {
            match t {
                TrayAction::ToggleShow => {
                    bar_visible = !bar_visible;
                    settings.show_island = bar_visible;
                    save_settings(&settings);
                    if bar_visible {
                        let _ = conn.map_window(bar_win);
                        let _ = conn.configure_window(
                            bar_win,
                            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                        );
                        needs_repaint = true;
                    } else {
                        let _ = conn.unmap_window(bar_win);
                    }
                }
                TrayAction::ToggleBangla => {
                    settings.english_passthrough = !settings.english_passthrough;
                    save_settings(&settings);
                    sync_ime_backend(
                        backend,
                        &settings.active_layout,
                        !settings.english_passthrough,
                    );
                    needs_repaint = true;
                }
                TrayAction::ShowContextMenu(x, y) => {
                    open_menu_at(
                        &conn,
                        x,
                        y,
                        &mon,
                        base_top,
                        &mut menu_open,
                        &mut menu_rect,
                        &settings,
                        bar_visible,
                    );
                }
            }
        }

        let mut pending_cmd: Option<IslandCommand> = None;

        // Drain X11 events
        while let Ok(Some(ev)) = conn.poll_for_event() {
            match ev {
                Event::ConfigureNotify(cn) if cn.window == root => {
                    mon = query_primary_monitor(&conn, root, cn.width as i32);
                    center_x = mon.x + mon.width / 2;
                    base_top = mon.y;
                    let _ = conn.configure_window(
                        bar_win,
                        &ConfigureWindowAux::new().x(center_x - cur_w / 2).y(cur_y),
                    );
                }
                Event::SelectionRequest(req) => {
                    if let Some(ref atoms) = clip_atoms {
                        handle_selection_request(&conn, &req, atoms, owned_clipboard.as_deref());
                    }
                }
                Event::SelectionClear(_) => {
                    owned_clipboard = None;
                }
                Event::ButtonPress(bp) => {
                    if bp.event == menu_win {
                        let idx = ((bp.event_y as i32 - 6) / menu_row_h).max(0) as usize;
                        let items = build_context_menu(&settings, bar_visible);
                        if let Some(item) = items.get(idx) {
                            pending_cmd = Some(item.cmd);
                        }
                        let _ = conn.unmap_window(menu_win);
                        menu_open = false;
                    } else if bp.event == bar_win {
                        if bp.detail == 3 {
                            // Right-click opens popup menu
                            open_menu_at(
                                &conn,
                                bp.root_x as i32,
                                bp.root_y as i32,
                                &mon,
                                base_top,
                                &mut menu_open,
                                &mut menu_rect,
                                &settings,
                                bar_visible,
                            );
                        } else if bp.detail == 1 {
                            if menu_open {
                                let _ = conn.unmap_window(menu_win);
                                menu_open = false;
                            }
                            if expand_progress > 0.7 {
                                let x = bp.event_x as i32;
                                let y = bp.event_y as i32;
                                for b in build_expanded_buttons(&settings) {
                                    if x >= b.left && x <= b.right && y >= b.top && y <= b.bottom {
                                        pending_cmd = Some(b.cmd);
                                        break;
                                    }
                                }
                            } else {
                                pending_cmd = Some(IslandCommand::ToggleBangla);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Close context menu if pointer clicks outside it or handle menu command
        if let Some(cmd) = pending_cmd {
            match cmd {
                IslandCommand::Exit => {
                    running = false;
                }
                IslandCommand::ToggleBar => {
                    bar_visible = !bar_visible;
                    settings.show_island = bar_visible;
                    save_settings(&settings);
                    if bar_visible {
                        let _ = conn.map_window(bar_win);
                    } else {
                        let _ = conn.unmap_window(bar_win);
                    }
                }
                IslandCommand::ToggleAutoHide => {
                    settings.auto_hide = !settings.auto_hide;
                    unhover_ticks = 0;
                    save_settings(&settings);
                }
                IslandCommand::ToggleDarkTheme => {
                    settings.dark_theme = !settings.dark_theme;
                    save_settings(&settings);
                }
                IslandCommand::ToggleBangla => {
                    settings.english_passthrough = !settings.english_passthrough;
                    save_settings(&settings);
                    sync_ime_backend(
                        backend,
                        &settings.active_layout,
                        !settings.english_passthrough,
                    );
                }
                IslandCommand::ToggleBijoyAnsi => {
                    settings.bijoy_ansi_output = !settings.bijoy_ansi_output;
                    if settings.bijoy_ansi_output {
                        settings.active_layout = "bijoy-classic".to_string();
                        settings.english_passthrough = false;
                    }
                    save_settings(&settings);
                    sync_ime_backend(
                        backend,
                        &settings.active_layout,
                        !settings.english_passthrough,
                    );
                }
                IslandCommand::LayoutAvro => {
                    settings.active_layout = "avro-phonetic".to_string();
                    settings.bijoy_ansi_output = false;
                    settings.english_passthrough = false;
                    save_settings(&settings);
                    sync_ime_backend(backend, &settings.active_layout, true);
                }
                IslandCommand::LayoutBijoy => {
                    settings.active_layout = "bijoy-classic".to_string();
                    settings.bijoy_ansi_output = false;
                    settings.english_passthrough = false;
                    save_settings(&settings);
                    sync_ime_backend(backend, &settings.active_layout, true);
                }
                IslandCommand::LayoutUnijoy => {
                    settings.active_layout = "unijoy".to_string();
                    settings.bijoy_ansi_output = false;
                    settings.english_passthrough = false;
                    save_settings(&settings);
                    sync_ime_backend(backend, &settings.active_layout, true);
                }
                IslandCommand::LayoutProbhat => {
                    settings.active_layout = "probhat".to_string();
                    settings.bijoy_ansi_output = false;
                    settings.english_passthrough = false;
                    save_settings(&settings);
                    sync_ime_backend(backend, &settings.active_layout, true);
                }
                IslandCommand::LayoutNational => {
                    settings.active_layout = "national-jatiya".to_string();
                    settings.bijoy_ansi_output = false;
                    settings.english_passthrough = false;
                    save_settings(&settings);
                    sync_ime_backend(backend, &settings.active_layout, true);
                }
                IslandCommand::TogglePreview => {
                    settings.preview_enabled = !settings.preview_enabled;
                    save_settings(&settings);
                }
                IslandCommand::ToggleAutocorrect => {
                    settings.autocorrect_enabled = !settings.autocorrect_enabled;
                    save_settings(&settings);
                }
                IslandCommand::ToggleAsciiDigits => {
                    settings.ascii_digits = !settings.ascii_digits;
                    save_settings(&settings);
                }
                IslandCommand::ClipUniToBijoy => {
                    if let Some(ref atoms) = clip_atoms {
                        let msg = run_clipboard_tool(
                            &conn,
                            bar_win,
                            atoms,
                            &mut owned_clipboard,
                            ClipboardTool::UnicodeToBijoy,
                        );
                        toast = Some((msg, Instant::now() + Duration::from_secs(3)));
                    }
                }
                IslandCommand::ClipBijoyToUni => {
                    if let Some(ref atoms) = clip_atoms {
                        let msg = run_clipboard_tool(
                            &conn,
                            bar_win,
                            atoms,
                            &mut owned_clipboard,
                            ClipboardTool::BijoyToUnicode,
                        );
                        toast = Some((msg, Instant::now() + Duration::from_secs(3)));
                    }
                }
                IslandCommand::ClipSpellcheck => {
                    if let Some(ref atoms) = clip_atoms {
                        let msg = run_clipboard_tool(
                            &conn,
                            bar_win,
                            atoms,
                            &mut owned_clipboard,
                            ClipboardTool::SpellCheck,
                        );
                        toast = Some((msg, Instant::now() + Duration::from_secs(4)));
                    }
                }
            }
            last_cfg_mtime = cfg_path.as_deref().and_then(file_mtime);
            needs_repaint = true;
        }

        // Step Dynamic Island hover-expand & auto-hide animation (60 FPS when visible)
        if bar_visible {
            if let Ok(Ok(ptr_reply)) = conn.query_pointer(root).map(|c| c.reply()) {
                let px = ptr_reply.root_x as i32;
                let py = ptr_reply.root_y as i32;

                // Dismiss context menu if clicking/moving far outside when mouse button pressed
                if menu_open && (ptr_reply.mask.bits() & 0x0500) != 0 {
                    let (mx, my, mw, mh) = menu_rect;
                    if px < mx || px > mx + mw || py < my || py > my + mh {
                        let _ = conn.unmap_window(menu_win);
                        menu_open = false;
                    }
                }

                let is_expanded_area = expand_progress > 0.15;
                let in_hover_zone = if menu_open {
                    true
                } else if is_expanded_area {
                    px >= center_x - EXPANDED_WIDTH / 2 - 18
                        && px <= center_x + EXPANDED_WIDTH / 2 + 18
                        && py >= base_top
                        && py <= base_top + 6 + EXPANDED_HEIGHT + 18
                } else if settings.auto_hide {
                    px >= center_x - 170
                        && px <= center_x + 170
                        && py >= base_top
                        && py <= base_top + 22
                } else {
                    px >= center_x - COMPACT_WIDTH / 2 - 10
                        && px <= center_x + COMPACT_WIDTH / 2 + 10
                        && py >= base_top
                        && py <= base_top + 6 + COMPACT_HEIGHT + 10
                };

                if in_hover_zone {
                    unhover_ticks = 0;
                    target_expand = 1.0;
                } else if target_expand > 0.5 {
                    unhover_ticks = unhover_ticks.saturating_add(1);
                    if unhover_ticks > 18 {
                        target_expand = 0.0;
                    }
                }
            }

            let target_vis = if settings.auto_hide && target_expand < 0.5 {
                0.0
            } else {
                1.0
            };

            let prev_exp = expand_progress;
            let prev_vis = visibility_progress;

            expand_progress += (target_expand - expand_progress) * 0.24;
            if (target_expand - expand_progress).abs() < 0.015 {
                expand_progress = target_expand;
            }
            visibility_progress += (target_vis - visibility_progress) * 0.24;
            if (target_vis - visibility_progress).abs() < 0.015 {
                visibility_progress = target_vis;
            }

            let base_w =
                PEEK_WIDTH as f32 + (COMPACT_WIDTH - PEEK_WIDTH) as f32 * visibility_progress;
            let base_h =
                PEEK_HEIGHT as f32 + (COMPACT_HEIGHT - PEEK_HEIGHT) as f32 * visibility_progress;
            let base_y = 6.0 * visibility_progress;

            let w = (base_w + (EXPANDED_WIDTH as f32 - base_w) * expand_progress).round() as i32;
            let h = (base_h + (EXPANDED_HEIGHT as f32 - base_h) * expand_progress).round() as i32;
            let y = base_top + (base_y + (6.0 - base_y) * expand_progress).round() as i32;
            let radius =
                (6.0 + 5.0 * visibility_progress + 2.0 * expand_progress).round() as i32;

            let prev_geom = (cur_w, cur_h, cur_y, cur_radius);
            let geom_changed = w != cur_w || h != cur_h || y != cur_y || radius != cur_radius;
            let anim_changed = geom_changed
                || (expand_progress - prev_exp).abs() > 0.001
                || (visibility_progress - prev_vis).abs() > 0.001;

            if anim_changed {
                cur_w = w;
                cur_h = h;
                cur_y = y;
                cur_radius = radius;
                needs_repaint = true;
            }

            if needs_repaint {
                let pixels = renderer.render_island(&IslandFrame {
                    w: cur_w,
                    h: cur_h,
                    expand_progress,
                    visibility_progress,
                    settings: &settings,
                    live: &live_state,
                    backend,
                    toast: toast.as_ref().map(|(m, _)| m.as_str()),
                });
                present_frame_atomic(
                    &conn,
                    bar_win,
                    depth,
                    RectBox {
                        x: center_x - cur_w / 2,
                        y: cur_y,
                        w: cur_w,
                        h: cur_h,
                    },
                    cur_radius,
                    &pixels,
                    geom_changed || prev_geom != (cur_w, cur_h, cur_y, cur_radius),
                );
                needs_repaint = false;
            }
        }

        let _ = conn.flush();
        std::thread::sleep(Duration::from_millis(16));
    }

    let _ = std::fs::remove_file(runtime_socket_path());
    Ok(())
}
