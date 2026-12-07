//! Native X11 `CLIPBOARD` read/write via `x11rb` (plus optional `wl-copy`/`xclip` fallback)
//! wired to `keymy-core`'s offline Unicode<->Bijoy converter and offline SpellChecker.

use keymy_core::{bijoy_to_unicode, unicode_to_bijoy, SpellChecker, SuggestionEngine};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, EventMask, PropMode, SelectionNotifyEvent,
    SelectionRequestEvent, Window,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperConnectionExt;

pub struct ClipboardAtoms {
    pub clipboard: Atom,
    pub utf8_string: Atom,
    pub targets: Atom,
    pub text: Atom,
    pub prop: Atom,
}

impl ClipboardAtoms {
    pub fn intern(conn: &RustConnection) -> Option<Self> {
        let clipboard = conn.intern_atom(false, b"CLIPBOARD").ok()?.reply().ok()?.atom;
        let utf8_string = conn.intern_atom(false, b"UTF8_STRING").ok()?.reply().ok()?.atom;
        let targets = conn.intern_atom(false, b"TARGETS").ok()?.reply().ok()?.atom;
        let text = conn.intern_atom(false, b"TEXT").ok()?.reply().ok()?.atom;
        let prop = conn.intern_atom(false, b"KEYMY_CLIP_PROP").ok()?.reply().ok()?.atom;
        Some(Self {
            clipboard,
            utf8_string,
            targets,
            text,
            prop,
        })
    }
}

pub fn read_clipboard(
    conn: &RustConnection,
    win: Window,
    atoms: &ClipboardAtoms,
    owned_text: Option<&str>,
) -> Option<String> {
    if let Ok(owner) = conn.get_selection_owner(atoms.clipboard).ok()?.reply() {
        if owner.owner == win {
            return owned_text.map(ToString::to_string);
        }
        if owner.owner != x11rb::NONE {
            for target in [atoms.utf8_string, AtomEnum::STRING.into()] {
                if let Some(s) = request_x11_selection(conn, win, atoms, target) {
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }

    // Fallback to CLI clipboard helpers if running under Wayland or another clipboard manager.
    for (bin, args) in [
        ("wl-paste", &["--no-newline"][..]),
        ("xclip", &["-o", "-selection", "clipboard"][..]),
        ("xsel", &["--clipboard", "--output"][..]),
    ] {
        if let Ok(out) = Command::new(bin).args(args).output() {
            if out.status.success() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }
    None
}

fn request_x11_selection(
    conn: &RustConnection,
    win: Window,
    atoms: &ClipboardAtoms,
    target: Atom,
) -> Option<String> {
    let _ = conn.delete_property(win, atoms.prop);
    conn.convert_selection(win, atoms.clipboard, target, atoms.prop, x11rb::CURRENT_TIME)
        .ok()?;
    conn.flush().ok()?;

    let deadline = Instant::now() + Duration::from_millis(350);
    while Instant::now() < deadline {
        while let Ok(Some(ev)) = conn.poll_for_event() {
            if let Event::SelectionNotify(sn) = ev {
                if sn.selection == atoms.clipboard && sn.property != x11rb::NONE {
                    let reply = conn
                        .get_property(true, win, atoms.prop, AtomEnum::ANY, 0, 1024 * 1024)
                        .ok()?
                        .reply()
                        .ok()?;
                    return String::from_utf8(reply.value).ok();
                }
                return None;
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    None
}

pub fn write_clipboard(
    conn: &RustConnection,
    win: Window,
    atoms: &ClipboardAtoms,
    text: &str,
    owned_slot: &mut Option<String>,
) {
    *owned_slot = Some(text.to_string());
    let _ = conn.set_selection_owner(win, atoms.clipboard, x11rb::CURRENT_TIME);
    let _ = conn.flush();

    // Best-effort mirror to wl-copy/xclip/xsel if installed so clipboard survives exit.
    let owned = text.to_string();
    std::thread::spawn(move || {
        for (bin, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-i", "-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--input"][..]),
        ] {
            if let Ok(mut child) = Command::new(bin)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(owned.as_bytes());
                }
                let _ = child.wait();
                break;
            }
        }
    });
}

pub fn handle_selection_request(
    conn: &RustConnection,
    req: &SelectionRequestEvent,
    atoms: &ClipboardAtoms,
    owned_text: Option<&str>,
) {
    let property = if req.property == x11rb::NONE {
        req.target
    } else {
        req.property
    };

    let mut served = false;
    if req.selection == atoms.clipboard {
        if let Some(text) = owned_text {
            if req.target == atoms.targets {
                let supported: [u32; 4] = [
                    atoms.targets,
                    atoms.utf8_string,
                    AtomEnum::STRING.into(),
                    atoms.text,
                ];
                let _ = conn.change_property32(
                    PropMode::REPLACE,
                    req.requestor,
                    property,
                    AtomEnum::ATOM,
                    &supported,
                );
                served = true;
            } else if req.target == atoms.utf8_string
                || req.target == u32::from(AtomEnum::STRING)
                || req.target == atoms.text
            {
                let _ = conn.change_property8(
                    PropMode::REPLACE,
                    req.requestor,
                    property,
                    req.target,
                    text.as_bytes(),
                );
                served = true;
            }
        }
    }

    let notify = SelectionNotifyEvent {
        response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: req.time,
        requestor: req.requestor,
        selection: req.selection,
        target: req.target,
        property: if served { property } else { x11rb::NONE },
    };
    let _ = conn.send_event(false, req.requestor, EventMask::NO_EVENT, notify);
    let _ = conn.flush();
}

pub fn run_clipboard_tool(
    conn: &RustConnection,
    win: Window,
    atoms: &ClipboardAtoms,
    owned_slot: &mut Option<String>,
    mode: ClipboardTool,
) -> String {
    let Some(text) = read_clipboard(conn, win, atoms, owned_slot.as_deref()) else {
        return "Clipboard empty (copy Bangla/Bijoy text first)".to_string();
    };
    match mode {
        ClipboardTool::UnicodeToBijoy => {
            let converted = unicode_to_bijoy(&text);
            write_clipboard(conn, win, atoms, &converted, owned_slot);
            "Converted clipboard: Unicode -> Bijoy ANSI".to_string()
        }
        ClipboardTool::BijoyToUnicode => {
            let converted = bijoy_to_unicode(&text);
            write_clipboard(conn, win, atoms, &converted, owned_slot);
            "Converted clipboard: Bijoy ANSI -> Unicode".to_string()
        }
        ClipboardTool::SpellCheck => {
            let Ok(dict) = SuggestionEngine::bundled() else {
                return "Bundled dictionary unavailable".to_string();
            };
            let checker = SpellChecker::new(&dict);
            let issues = checker.check_text(&text, 3);
            if issues.is_empty() {
                "Spell check: all words valid!".to_string()
            } else {
                let first = &issues[0];
                let sugg = if first.suggestions.is_empty() {
                    "—".to_string()
                } else {
                    first.suggestions.join(", ")
                };
                format!("{} issue(s): '{}' -> {}", issues.len(), first.word, sugg)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ClipboardTool {
    UnicodeToBijoy,
    BijoyToUnicode,
    SpellCheck,
}
