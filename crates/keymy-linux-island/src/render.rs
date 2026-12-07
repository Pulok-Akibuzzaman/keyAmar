//! Double-buffered Cairo + PangoCairo renderer (loaded dynamically via `dlopen`)
//! with a pure-Rust pixel fallback and 1-bit X11 shape mask generator.

use crate::state::{build_expanded_buttons, ImeBackend, LiveState, SharedSettings};
use std::ffi::{c_char, c_double, c_int, c_uint, c_void, CString};
use std::ptr;

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/keyamar-icon-64.png");
const CAIRO_FORMAT_ARGB32: c_int = 0;
const CAIRO_STATUS_SUCCESS: c_int = 0;
const CAIRO_STATUS_READ_ERROR: c_int = 10;
const PANGO_SCALE: c_int = 1024;
const PANGO_ELLIPSIZE_END: c_int = 3;
const PANGO_ALIGN_LEFT: c_int = 0;
const PANGO_ALIGN_CENTER: c_int = 1;

#[derive(Clone, Copy)]
pub struct RectBox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct IslandFrame<'a> {
    pub w: i32,
    pub h: i32,
    pub expand_progress: f32,
    pub visibility_progress: f32,
    pub settings: &'a SharedSettings,
    pub live: &'a LiveState,
    pub backend: ImeBackend,
    pub toast: Option<&'a str>,
}

#[derive(Clone, Copy)]
struct Rgb {
    r: f64,
    g: f64,
    b: f64,
}

impl Rgb {
    const fn from_u8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
        }
    }

    const fn as_bgra_u32(self) -> [u8; 4] {
        [
            (self.b * 255.0) as u8,
            (self.g * 255.0) as u8,
            (self.r * 255.0) as u8,
            255,
        ]
    }
}

#[derive(Clone, Copy)]
struct PillStyle {
    fill: Rgb,
    border: Rgb,
    text: Rgb,
}

struct ThemePalette {
    bg: Rgb,
    border: Rgb,
    card_bg: Rgb,
    active_bg: Rgb,
    fg: Rgb,
    muted_fg: Rgb,
    active_fg: Rgb,
}

fn palette(dark: bool) -> ThemePalette {
    if dark {
        ThemePalette {
            bg: Rgb::from_u8(0x10, 0x15, 0x1B),        // Deep obsidian dynamic island
            border: Rgb::from_u8(0x2D, 0x39, 0x47),
            card_bg: Rgb::from_u8(0x1E, 0x24, 0x2B),
            active_bg: Rgb::from_u8(0x16, 0xA3, 0x4A), // Emerald Bangla accent
            fg: Rgb::from_u8(0xF5, 0xF8, 0xFA),
            muted_fg: Rgb::from_u8(0xA3, 0xAD, 0xB8),
            active_fg: Rgb::from_u8(0xFF, 0xFF, 0xFF),
        }
    } else {
        ThemePalette {
            bg: Rgb::from_u8(0xF6, 0xF8, 0xFA),
            border: Rgb::from_u8(0xC4, 0xCE, 0xD6),
            card_bg: Rgb::from_u8(0xE4, 0xE9, 0xED),
            active_bg: Rgb::from_u8(0x32, 0x7D, 0x2E),
            fg: Rgb::from_u8(0x18, 0x1B, 0x1E),
            muted_fg: Rgb::from_u8(0x58, 0x5F, 0x66),
            active_fg: Rgb::from_u8(0xFF, 0xFF, 0xFF),
        }
    }
}

struct PngReader<'a> {
    data: &'a [u8],
    offset: usize,
}

extern "C" fn read_png_from_slice(
    closure: *mut c_void,
    data: *mut u8,
    length: c_uint,
) -> c_int {
    if closure.is_null() || data.is_null() {
        return CAIRO_STATUS_READ_ERROR;
    }
    let reader = unsafe { &mut *(closure as *mut PngReader<'_>) };
    let need = length as usize;
    if reader.offset + need > reader.data.len() {
        return CAIRO_STATUS_READ_ERROR;
    }
    unsafe {
        ptr::copy_nonoverlapping(reader.data.as_ptr().add(reader.offset), data, need);
    }
    reader.offset += need;
    CAIRO_STATUS_SUCCESS
}

struct CairoPangoFns {
    _cairo_lib: *mut c_void,
    _pangocairo_lib: *mut c_void,
    _gobject_lib: *mut c_void,
    cairo_image_surface_create: unsafe extern "C" fn(c_int, c_int, c_int) -> *mut c_void,
    cairo_image_surface_create_from_png_stream: unsafe extern "C" fn(
        extern "C" fn(*mut c_void, *mut u8, c_uint) -> c_int,
        *mut c_void,
    ) -> *mut c_void,
    cairo_image_surface_get_data: unsafe extern "C" fn(*mut c_void) -> *mut u8,
    cairo_image_surface_get_stride: unsafe extern "C" fn(*mut c_void) -> c_int,
    cairo_image_surface_get_width: unsafe extern "C" fn(*mut c_void) -> c_int,
    cairo_image_surface_get_height: unsafe extern "C" fn(*mut c_void) -> c_int,
    cairo_surface_flush: unsafe extern "C" fn(*mut c_void),
    cairo_surface_destroy: unsafe extern "C" fn(*mut c_void),
    cairo_surface_status: unsafe extern "C" fn(*mut c_void) -> c_int,
    cairo_create: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    cairo_destroy: unsafe extern "C" fn(*mut c_void),
    cairo_save: unsafe extern "C" fn(*mut c_void),
    cairo_restore: unsafe extern "C" fn(*mut c_void),
    cairo_translate: unsafe extern "C" fn(*mut c_void, c_double, c_double),
    cairo_scale: unsafe extern "C" fn(*mut c_void, c_double, c_double),
    cairo_set_source_rgb: unsafe extern "C" fn(*mut c_void, c_double, c_double, c_double),
    cairo_set_source_surface: unsafe extern "C" fn(*mut c_void, *mut c_void, c_double, c_double),
    cairo_set_line_width: unsafe extern "C" fn(*mut c_void, c_double),
    cairo_new_sub_path: unsafe extern "C" fn(*mut c_void),
    cairo_arc:
        unsafe extern "C" fn(*mut c_void, c_double, c_double, c_double, c_double, c_double),
    cairo_close_path: unsafe extern "C" fn(*mut c_void),
    cairo_fill: unsafe extern "C" fn(*mut c_void),
    cairo_fill_preserve: unsafe extern "C" fn(*mut c_void),
    cairo_stroke: unsafe extern "C" fn(*mut c_void),
    cairo_paint: unsafe extern "C" fn(*mut c_void),
    cairo_rectangle: unsafe extern "C" fn(*mut c_void, c_double, c_double, c_double, c_double),
    cairo_move_to: unsafe extern "C" fn(*mut c_void, c_double, c_double),
    pango_cairo_create_layout: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    pango_cairo_show_layout: unsafe extern "C" fn(*mut c_void, *mut c_void),
    pango_font_description_from_string: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    pango_font_description_free: unsafe extern "C" fn(*mut c_void),
    pango_layout_set_font_description: unsafe extern "C" fn(*mut c_void, *const c_void),
    pango_layout_set_text: unsafe extern "C" fn(*mut c_void, *const c_char, c_int),
    pango_layout_set_width: unsafe extern "C" fn(*mut c_void, c_int),
    pango_layout_set_ellipsize: unsafe extern "C" fn(*mut c_void, c_int),
    pango_layout_set_alignment: unsafe extern "C" fn(*mut c_void, c_int),
    pango_layout_get_pixel_size: unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int),
    g_object_unref: unsafe extern "C" fn(*mut c_void),
}

unsafe fn dlopen_any(names: &[&str]) -> *mut c_void {
    for name in names {
        if let Ok(c) = CString::new(*name) {
            let handle = libc::dlopen(c.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
            if !handle.is_null() {
                return handle;
            }
        }
    }
    ptr::null_mut()
}

unsafe fn dlsym_fn<T>(lib: *mut c_void, name: &str) -> Option<T> {
    let c = CString::new(name).ok()?;
    let ptr = libc::dlsym(lib, c.as_ptr());
    if ptr.is_null() {
        return None;
    }
    Some(std::mem::transmute_copy(&ptr))
}

impl CairoPangoFns {
    fn load() -> Option<Self> {
        unsafe {
            let cairo = dlopen_any(&["libcairo.so.2", "libcairo.so"]);
            let pango = dlopen_any(&["libpangocairo-1.0.so.0", "libpangocairo-1.0.so"]);
            let gobj = dlopen_any(&["libgobject-2.0.so.0", "libgobject-2.0.so"]);
            if cairo.is_null() || pango.is_null() || gobj.is_null() {
                return None;
            }
            Some(Self {
                _cairo_lib: cairo,
                _pangocairo_lib: pango,
                _gobject_lib: gobj,
                cairo_image_surface_create: dlsym_fn(cairo, "cairo_image_surface_create")?,
                cairo_image_surface_create_from_png_stream: dlsym_fn(
                    cairo,
                    "cairo_image_surface_create_from_png_stream",
                )?,
                cairo_image_surface_get_data: dlsym_fn(cairo, "cairo_image_surface_get_data")?,
                cairo_image_surface_get_stride: dlsym_fn(cairo, "cairo_image_surface_get_stride")?,
                cairo_image_surface_get_width: dlsym_fn(cairo, "cairo_image_surface_get_width")?,
                cairo_image_surface_get_height: dlsym_fn(cairo, "cairo_image_surface_get_height")?,
                cairo_surface_flush: dlsym_fn(cairo, "cairo_surface_flush")?,
                cairo_surface_destroy: dlsym_fn(cairo, "cairo_surface_destroy")?,
                cairo_surface_status: dlsym_fn(cairo, "cairo_surface_status")?,
                cairo_create: dlsym_fn(cairo, "cairo_create")?,
                cairo_destroy: dlsym_fn(cairo, "cairo_destroy")?,
                cairo_save: dlsym_fn(cairo, "cairo_save")?,
                cairo_restore: dlsym_fn(cairo, "cairo_restore")?,
                cairo_translate: dlsym_fn(cairo, "cairo_translate")?,
                cairo_scale: dlsym_fn(cairo, "cairo_scale")?,
                cairo_set_source_rgb: dlsym_fn(cairo, "cairo_set_source_rgb")?,
                cairo_set_source_surface: dlsym_fn(cairo, "cairo_set_source_surface")?,
                cairo_set_line_width: dlsym_fn(cairo, "cairo_set_line_width")?,
                cairo_new_sub_path: dlsym_fn(cairo, "cairo_new_sub_path")?,
                cairo_arc: dlsym_fn(cairo, "cairo_arc")?,
                cairo_close_path: dlsym_fn(cairo, "cairo_close_path")?,
                cairo_fill: dlsym_fn(cairo, "cairo_fill")?,
                cairo_fill_preserve: dlsym_fn(cairo, "cairo_fill_preserve")?,
                cairo_stroke: dlsym_fn(cairo, "cairo_stroke")?,
                cairo_paint: dlsym_fn(cairo, "cairo_paint")?,
                cairo_rectangle: dlsym_fn(cairo, "cairo_rectangle")?,
                cairo_move_to: dlsym_fn(cairo, "cairo_move_to")?,
                pango_cairo_create_layout: dlsym_fn(pango, "pango_cairo_create_layout")?,
                pango_cairo_show_layout: dlsym_fn(pango, "pango_cairo_show_layout")?,
                pango_font_description_from_string: dlsym_fn(
                    pango,
                    "pango_font_description_from_string",
                )?,
                pango_font_description_free: dlsym_fn(pango, "pango_font_description_free")?,
                pango_layout_set_font_description: dlsym_fn(
                    pango,
                    "pango_layout_set_font_description",
                )?,
                pango_layout_set_text: dlsym_fn(pango, "pango_layout_set_text")?,
                pango_layout_set_width: dlsym_fn(pango, "pango_layout_set_width")?,
                pango_layout_set_ellipsize: dlsym_fn(pango, "pango_layout_set_ellipsize")?,
                pango_layout_set_alignment: dlsym_fn(pango, "pango_layout_set_alignment")?,
                pango_layout_get_pixel_size: dlsym_fn(pango, "pango_layout_get_pixel_size")?,
                g_object_unref: dlsym_fn(gobj, "g_object_unref")?,
            })
        }
    }

    unsafe fn rounded_rect_path(
        &self,
        cr: *mut c_void,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
    ) {
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        let deg = std::f64::consts::PI / 180.0;
        (self.cairo_new_sub_path)(cr);
        (self.cairo_arc)(cr, x + w - r, y + r, r, -90.0 * deg, 0.0 * deg);
        (self.cairo_arc)(cr, x + w - r, y + h - r, r, 0.0 * deg, 90.0 * deg);
        (self.cairo_arc)(cr, x + r, y + h - r, r, 90.0 * deg, 180.0 * deg);
        (self.cairo_arc)(cr, x + r, y + r, r, 180.0 * deg, 270.0 * deg);
        (self.cairo_close_path)(cr);
    }

    unsafe fn draw_text(
        &self,
        cr: *mut c_void,
        font_desc: *mut c_void,
        color: Rgb,
        rect: RectBox,
        centered: bool,
        text: &str,
    ) {
        let layout = (self.pango_cairo_create_layout)(cr);
        if layout.is_null() {
            return;
        }
        (self.pango_layout_set_font_description)(layout, font_desc);
        (self.pango_layout_set_width)(layout, (rect.w.max(1)) * PANGO_SCALE);
        (self.pango_layout_set_ellipsize)(layout, PANGO_ELLIPSIZE_END);
        (self.pango_layout_set_alignment)(
            layout,
            if centered {
                PANGO_ALIGN_CENTER
            } else {
                PANGO_ALIGN_LEFT
            },
        );
        let bytes = text.as_bytes();
        (self.pango_layout_set_text)(layout, bytes.as_ptr() as *const c_char, bytes.len() as c_int);

        let mut tw = 0;
        let mut th = 0;
        (self.pango_layout_get_pixel_size)(layout, &mut tw, &mut th);
        let text_y = rect.y + ((rect.h - th) / 2).max(0);

        (self.cairo_set_source_rgb)(cr, color.r, color.g, color.b);
        (self.cairo_move_to)(cr, rect.x as f64, text_y as f64);
        (self.pango_cairo_show_layout)(cr, layout);
        (self.g_object_unref)(layout);
    }

    unsafe fn draw_pill(
        &self,
        cr: *mut c_void,
        font_desc: *mut c_void,
        rect: RectBox,
        style: PillStyle,
        label: &str,
    ) {
        let w = rect.w.max(1) as f64;
        let h = rect.h.max(1) as f64;
        self.rounded_rect_path(cr, rect.x as f64 + 0.5, rect.y as f64 + 0.5, w - 1.0, h - 1.0, 6.0);
        (self.cairo_set_source_rgb)(cr, style.fill.r, style.fill.g, style.fill.b);
        (self.cairo_fill_preserve)(cr);
        (self.cairo_set_source_rgb)(cr, style.border.r, style.border.g, style.border.b);
        (self.cairo_set_line_width)(cr, 1.0);
        (self.cairo_stroke)(cr);

        self.draw_text(
            cr,
            font_desc,
            style.text,
            RectBox {
                x: rect.x + 4,
                y: rect.y,
                w: (rect.w - 8).max(1),
                h: rect.h,
            },
            true,
            label,
        );
    }

    unsafe fn draw_icon(&self, cr: *mut c_void, icon_surface: *mut c_void, x: i32, y: i32, size: i32) {
        if icon_surface.is_null() {
            return;
        }
        let iw = (self.cairo_image_surface_get_width)(icon_surface);
        let ih = (self.cairo_image_surface_get_height)(icon_surface);
        if iw <= 0 || ih <= 0 {
            return;
        }
        (self.cairo_save)(cr);
        (self.cairo_translate)(cr, x as f64, y as f64);
        (self.cairo_scale)(cr, size as f64 / iw as f64, size as f64 / ih as f64);
        (self.cairo_set_source_surface)(cr, icon_surface, 0.0, 0.0);
        (self.cairo_paint)(cr);
        (self.cairo_restore)(cr);
    }
}

pub struct IslandRenderer {
    fns: Option<CairoPangoFns>,
    icon_surface: *mut c_void,
    font_bold: *mut c_void,
    font_sm: *mut c_void,
}

impl IslandRenderer {
    pub fn new() -> Self {
        let fns = CairoPangoFns::load();
        let (icon_surface, font_bold, font_sm) = if let Some(ref f) = fns {
            unsafe {
                let mut reader = PngReader {
                    data: APP_ICON_PNG,
                    offset: 0,
                };
                let surf = (f.cairo_image_surface_create_from_png_stream)(
                    read_png_from_slice,
                    &mut reader as *mut _ as *mut c_void,
                );
                let icon = if !surf.is_null() && (f.cairo_surface_status)(surf) == CAIRO_STATUS_SUCCESS {
                    surf
                } else {
                    if !surf.is_null() {
                        (f.cairo_surface_destroy)(surf);
                    }
                    ptr::null_mut()
                };
                let b_desc = CString::new("Sans Bold 9.5").unwrap();
                let s_desc = CString::new("Sans SemiBold 8.5").unwrap();
                (
                    icon,
                    (f.pango_font_description_from_string)(b_desc.as_ptr()),
                    (f.pango_font_description_from_string)(s_desc.as_ptr()),
                )
            }
        } else {
            (ptr::null_mut(), ptr::null_mut(), ptr::null_mut())
        };
        Self {
            fns,
            icon_surface,
            font_bold,
            font_sm,
        }
    }

    pub fn render_island(&self, frame: &IslandFrame<'_>) -> Vec<u8> {
        let w = frame.w.max(1);
        let h = frame.h.max(1);
        let settings = frame.settings;
        let pal = palette(settings.dark_theme);
        let bangla_active = !settings.english_passthrough;

        if let Some(ref f) = self.fns {
            unsafe {
                let surface = (f.cairo_image_surface_create)(CAIRO_FORMAT_ARGB32, w, h);
                if !surface.is_null() && (f.cairo_surface_status)(surface) == CAIRO_STATUS_SUCCESS {
                    let cr = (f.cairo_create)(surface);
                    (f.cairo_set_source_rgb)(cr, pal.bg.r, pal.bg.g, pal.bg.b);
                    (f.cairo_rectangle)(cr, 0.0, 0.0, w as f64, h as f64);
                    (f.cairo_fill)(cr);

                    // Outer pill border
                    let corner_r = (6.0
                        + 5.0 * frame.visibility_progress as f64
                        + 2.0 * frame.expand_progress as f64)
                        .min((h as f64) / 2.0);
                    f.rounded_rect_path(
                        cr,
                        0.5,
                        0.5,
                        (w as f64 - 1.0).max(1.0),
                        (h as f64 - 1.0).max(1.0),
                        corner_r,
                    );
                    (f.cairo_set_source_rgb)(cr, pal.border.r, pal.border.g, pal.border.b);
                    (f.cairo_set_line_width)(cr, 1.0);
                    (f.cairo_stroke)(cr);

                    if frame.expand_progress > 0.65 {
                        f.draw_icon(cr, self.icon_surface, 14, 10, 22);
                        f.draw_text(
                            cr,
                            self.font_bold,
                            pal.fg,
                            RectBox {
                                x: 42,
                                y: 8,
                                w: 156,
                                h: 26,
                            },
                            false,
                            "keyAmar • Bangla Vasha",
                        );

                        for btn in build_expanded_buttons(settings) {
                            let fill = if btn.active { pal.active_bg } else { pal.card_bg };
                            let tcol = if btn.active { pal.active_fg } else { pal.fg };
                            f.draw_pill(
                                cr,
                                self.font_sm,
                                RectBox {
                                    x: btn.left,
                                    y: btn.top,
                                    w: btn.right - btn.left,
                                    h: btn.bottom - btn.top,
                                },
                                PillStyle {
                                    fill,
                                    border: pal.border,
                                    text: tcol,
                                },
                                &btn.label,
                            );
                        }

                        let status_line = if let Some(msg) = frame.toast {
                            msg.to_string()
                        } else {
                            format!(
                                "{}  |  Words: {}  |  Chars: {}  |  Auto: {}   •   F9 / Super+Space • Right-Click Menu",
                                frame.backend.as_str(),
                                frame.live.words_committed,
                                frame.live.bangla_chars_committed,
                                frame.live.autocorrects_applied
                            )
                        };
                        f.draw_pill(
                            cr,
                            self.font_sm,
                            RectBox {
                                x: 14,
                                y: 114,
                                w: 532,
                                h: 28,
                            },
                            PillStyle {
                                fill: pal.card_bg,
                                border: if frame.toast.is_some() {
                                    pal.active_bg
                                } else {
                                    pal.border
                                },
                                text: if frame.toast.is_some() {
                                    pal.fg
                                } else {
                                    pal.muted_fg
                                },
                            },
                            &status_line,
                        );
                    } else if frame.visibility_progress > 0.5 && h >= 26 {
                        f.draw_icon(cr, self.icon_surface, 10, (h - 22) / 2, 22);
                        f.draw_text(
                            cr,
                            self.font_bold,
                            pal.fg,
                            RectBox {
                                x: 36,
                                y: 4,
                                w: 76,
                                h: h - 8,
                            },
                            false,
                            "keyAmar",
                        );

                        let mode_label = if bangla_active {
                            if settings.bijoy_ansi_output {
                                "বিজয় ANSI"
                            } else {
                                match settings.active_layout.as_str() {
                                    "bijoy-classic" => "বিজয় • BN",
                                    "unijoy" => "ইউনিজয় • BN",
                                    "probhat" => "প্রভাত • BN",
                                    "national-jatiya" => "জাতীয় • BN",
                                    _ => "অভ্র • BN",
                                }
                            }
                        } else {
                            "English • EN"
                        };
                        let mode_fill = if bangla_active { pal.active_bg } else { pal.card_bg };
                        let mode_fg = if bangla_active { pal.active_fg } else { pal.fg };
                        f.draw_pill(
                            cr,
                            self.font_sm,
                            RectBox {
                                x: 116,
                                y: 6,
                                w: 120,
                                h: h - 12,
                            },
                            PillStyle {
                                fill: mode_fill,
                                border: pal.border,
                                text: mode_fg,
                            },
                            mode_label,
                        );
                        f.draw_pill(
                            cr,
                            self.font_sm,
                            RectBox {
                                x: 242,
                                y: 6,
                                w: (w - 252).max(1),
                                h: h - 12,
                            },
                            PillStyle {
                                fill: pal.card_bg,
                                border: pal.border,
                                text: pal.muted_fg,
                            },
                            "Hover ▾",
                        );
                    } else {
                        // Auto-Hide Top Notch Indicator
                        let pill_col = if bangla_active { pal.active_bg } else { pal.border };
                        f.rounded_rect_path(
                            cr,
                            (w / 2 - 28).max(2) as f64,
                            ((h - 4).max(2) / 2) as f64,
                            56.0_f64.min((w - 4).max(4) as f64),
                            4.0,
                            2.0,
                        );
                        (f.cairo_set_source_rgb)(cr, pill_col.r, pill_col.g, pill_col.b);
                        (f.cairo_fill)(cr);
                    }

                    (f.cairo_surface_flush)(surface);
                    let data_ptr = (f.cairo_image_surface_get_data)(surface);
                    let stride = (f.cairo_image_surface_get_stride)(surface) as usize;
                    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
                    for row in 0..(h as usize) {
                        let src_row = std::slice::from_raw_parts(data_ptr.add(row * stride), (w as usize) * 4);
                        out[row * (w as usize) * 4..(row + 1) * (w as usize) * 4].copy_from_slice(src_row);
                    }
                    (f.cairo_destroy)(cr);
                    (f.cairo_surface_destroy)(surface);
                    return out;
                }
            }
        }

        // Pure-Rust pixel fallback if Cairo/Pango shared libraries are unavailable.
        let bg = pal.bg.as_bgra_u32();
        let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
        for px in out.chunks_exact_mut(4) {
            px.copy_from_slice(&bg);
        }
        out
    }

    /// Renders a clean right-click popup menu (`w x (items.len() * row_h + pad*2)`).
    pub fn render_menu(&self, w: i32, row_h: i32, items: &[(&str, bool)], dark: bool) -> Vec<u8> {
        let pad = 6;
        let h = pad * 2 + (items.len() as i32) * row_h;
        let pal = palette(dark);

        if let Some(ref f) = self.fns {
            unsafe {
                let surface = (f.cairo_image_surface_create)(CAIRO_FORMAT_ARGB32, w, h);
                if !surface.is_null() && (f.cairo_surface_status)(surface) == CAIRO_STATUS_SUCCESS {
                    let cr = (f.cairo_create)(surface);
                    (f.cairo_set_source_rgb)(cr, pal.bg.r, pal.bg.g, pal.bg.b);
                    (f.cairo_rectangle)(cr, 0.0, 0.0, w as f64, h as f64);
                    (f.cairo_fill)(cr);

                    f.rounded_rect_path(cr, 0.5, 0.5, w as f64 - 1.0, h as f64 - 1.0, 8.0);
                    (f.cairo_set_source_rgb)(cr, pal.border.r, pal.border.g, pal.border.b);
                    (f.cairo_set_line_width)(cr, 1.0);
                    (f.cairo_stroke)(cr);

                    for (idx, (label, checked)) in items.iter().enumerate() {
                        let top = pad + (idx as i32) * row_h;
                        let text = if *checked {
                            format!("✓  {label}")
                        } else {
                            format!("    {label}")
                        };
                        f.draw_text(
                            cr,
                            self.font_sm,
                            if *checked { pal.active_bg } else { pal.fg },
                            RectBox {
                                x: 12,
                                y: top,
                                w: w - 24,
                                h: row_h,
                            },
                            false,
                            &text,
                        );
                    }

                    (f.cairo_surface_flush)(surface);
                    let data_ptr = (f.cairo_image_surface_get_data)(surface);
                    let stride = (f.cairo_image_surface_get_stride)(surface) as usize;
                    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
                    for row in 0..(h as usize) {
                        let src_row = std::slice::from_raw_parts(data_ptr.add(row * stride), (w as usize) * 4);
                        out[row * (w as usize) * 4..(row + 1) * (w as usize) * 4].copy_from_slice(src_row);
                    }
                    (f.cairo_destroy)(cr);
                    (f.cairo_surface_destroy)(surface);
                    return out;
                }
            }
        }
        vec![0x18u8; (w as usize) * (h as usize) * 4]
    }
}

impl Default for IslandRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IslandRenderer {
    fn drop(&mut self) {
        if let Some(ref f) = self.fns {
            unsafe {
                if !self.icon_surface.is_null() {
                    (f.cairo_surface_destroy)(self.icon_surface);
                }
                if !self.font_bold.is_null() {
                    (f.pango_font_description_free)(self.font_bold);
                }
                if !self.font_sm.is_null() {
                    (f.pango_font_description_free)(self.font_sm);
                }
            }
        }
    }
}

/// Builds a 1-bit-per-pixel X11 shape mask for rounded corners (`CreateRoundRectRgn` equivalent),
/// padded to X11's `bitmap_scanline_pad` (typically 32 bits = 4 bytes per row).
pub fn build_rounded_mask_bits(
    w: i32,
    h: i32,
    radius: i32,
    scanline_pad_bits: usize,
    msb_first: bool,
) -> Vec<u8> {
    let w = w.max(1) as usize;
    let h = h.max(1) as usize;
    let r = (radius.max(0) as usize).min(w / 2).min(h / 2);
    let pad = scanline_pad_bits.max(8);
    let bytes_per_row = w.div_ceil(pad) * (pad / 8);
    let mut bits = vec![0u8; bytes_per_row * h];

    let r_f = r as f64;
    for y in 0..h {
        for x in 0..w {
            let inside = if r == 0 {
                true
            } else {
                let dx = if x < r {
                    r_f - (x as f64 + 0.5)
                } else if x >= w - r {
                    (x as f64 + 0.5) - (w - r) as f64
                } else {
                    0.0
                };
                let dy = if y < r {
                    r_f - (y as f64 + 0.5)
                } else if y >= h - r {
                    (y as f64 + 0.5) - (h - r) as f64
                } else {
                    0.0
                };
                dx * dx + dy * dy <= r_f * r_f
            };
            if inside {
                let bit = if msb_first { 7 - (x % 8) } else { x % 8 };
                bits[y * bytes_per_row + (x / 8)] |= 1u8 << bit;
            }
        }
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_mask_cuts_corners_and_keeps_center() {
        let bits = build_rounded_mask_bits(32, 32, 10, 32, false);
        // Top-left pixel (0,0) outside rounded corner
        assert_eq!(bits[0] & 1, 0);
        // Center pixel (16,16) inside
        let bpr = 32usize.div_ceil(32) * 4;
        assert_ne!(bits[16 * bpr + 2] & 1, 0);
    }

    #[test]
    fn rounded_mask_pads_odd_widths_to_32bit_scanline() {
        for w in [160i32, 246, 319, 376, 421, 560] {
            let bits = build_rounded_mask_bits(w, 38, 12, 32, false);
            let expected_bpr = (w as usize).div_ceil(32) * 4;
            assert_eq!(expected_bpr % 4, 0);
            assert_eq!(bits.len(), expected_bpr * 38);
        }
    }
}
