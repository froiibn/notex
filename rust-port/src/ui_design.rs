//! Shared visual tokens for the workbench, app dialogs and native controls.
//! Editor syntax colors and explicitly configured fonts remain document settings.
use windows_sys::Win32::{Foundation::COLORREF, Graphics::Gdi::*};
use crate::workbench::{Palette, rgb};

pub const FONT_FAMILY: &str = "Segoe UI";
pub const BODY_PX: i32 = 13;
pub const DIALOG_PT: u8 = 9;
pub const SPACE: i32 = 4;
pub const CONTROL_RADIUS: i32 = 4;
pub const ICON_SIZE: i32 = 16;
pub const SIDEBAR_ROW: i32 = 30;
pub const SIDEBAR_RADIUS: i32 = 6;
/// Where the rows of the document column keep their highlight, icon and text.
pub const SIDEBAR_INSET: i32 = 6;
pub const SIDEBAR_LABEL: i32 = 14;
pub const SIDEBAR_ICON: i32 = 13;
pub const SIDEBAR_TEXT: i32 = 42;

pub fn palette(dark: bool, high_contrast: bool) -> Palette {
    if high_contrast {
        let color = |index| unsafe { GetSysColor(index) };
        return Palette {
            frame: color(COLOR_BTNFACE), sidebar: color(COLOR_WINDOW),
            surface: color(COLOR_WINDOW), control: color(COLOR_BTNFACE),
            hover: color(COLOR_HIGHLIGHT), selection: color(COLOR_HIGHLIGHT),
            secondary: color(COLOR_BTNFACE), border: color(COLOR_WINDOWTEXT),
            text: color(COLOR_WINDOWTEXT), muted: color(COLOR_WINDOWTEXT),
            accent: color(COLOR_HIGHLIGHT),
        };
    }
    let colors = if dark {
        [0x181818,0x202020,0x1e1e1e,0x292929,0x333333,0x37373d,
         0x252526,0x3b3b3f,0xe4e4e7,0xa1a1aa,0x3794ff]
    } else {
        [0xf8f8f7,0xf4f4f2,0xffffff,0xffffff,0xeeeef0,0xe5edfb,
         0xf0f0f2,0xdadadd,0x242428,0x64646e,0x2563eb]
    };
    let c = colors.map(rgb);
    Palette { frame:c[0], sidebar:c[1], surface:c[2], control:c[3], hover:c[4],
        selection:c[5], secondary:c[6], border:c[7], text:c[8], muted:c[9], accent:c[10] }
}

/// Old dialog resources used a bitmap-prone shell alias at 8pt. Interpret that
/// default as the standard UI font, while keeping explicit user font choices.
pub fn dialog_font(name: &str, points: u8) -> (&str, u8) {
    if points == 8 && matches!(name, "MS Shell Dlg" | "MS Shell Dlg 2") {
        (FONT_FAMILY, DIALOG_PT)
    } else { (name, points) }
}

/// Colors of the document column: quiet gray rows, of which only the active one stands out.
#[derive(Clone, Copy)]
pub struct Sidebar {
    pub label: COLORREF,
    pub text: COLORREF,
    pub icon: COLORREF,
    pub hover: COLORREF,
    pub active: COLORREF,
}

pub fn sidebar(palette: Palette) -> Sidebar {
    let colors = if palette.border == rgb(0x3b3b3f) {
        [0x8b8b94, 0xc6c6cb, 0x9b9ba4, 0x2a2a2b, 0x343437]
    } else if palette.border == rgb(0xdadadd) {
        [0x6e6e78, 0x4b4b54, 0x6b6b75, 0xebebe8, 0xe2e2df]
    } else {
        let Palette { text, hover, .. } = palette;
        return Sidebar { label: text, text, icon: text, hover, active: palette.selection };
    };
    let [label, text, icon, hover, active] = colors.map(rgb);
    Sidebar { label, text, icon, hover, active }
}

pub fn foreground(enabled: bool, palette: Palette) -> COLORREF {
    if enabled { palette.text } else { palette.muted }
}

pub fn primary_fill(pressed: bool, hot: bool) -> COLORREF {
    rgb(if pressed { 0x1e40af } else if hot { 0x1d4ed8 } else { 0x2563eb })
}

/// Decorative dividers are deliberately subtle; interactive outlines need
/// stronger contrast. Explicit custom edge colors still take precedence.
pub fn input_border(palette: Palette) -> COLORREF {
    if palette.border == rgb(0xdadadd) { rgb(0x8c8c96) }
    else if palette.border == rgb(0x3b3b3f) { rgb(0x74747c) }
    else { palette.border }
}
