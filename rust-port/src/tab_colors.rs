use std::path::Path;

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DC_BRUSH,
    DEFAULT_GUI_FONT, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DrawFocusRect, DrawTextW, FillRect, GetStockObject, GetSysColor, HDC, SelectObject, SetBkMode,
    SetDCBrushColor, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS};
use windows_sys::Win32::UI::Shell::PathCompactPathExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_GETFONT};

use crate::{dark_mode, dpi, editor::Theme, svg_icons, tab_drag, workbench};

pub const CLEAR: u16 = 44110;
pub const FIRST: u16 = CLEAR + 1;
pub const LAST: u16 = FIRST + 4;
pub const COUNT: u8 = 5;
pub const MAX_LABEL_UNITS: u16 = 257;

pub fn compact_label(label: &str, limit: u16) -> Option<String> {
    let limit = usize::from(limit.min(MAX_LABEL_UNITS));
    if limit == 0 {
        return None;
    }
    let source: Vec<_> = label.encode_utf16().chain([0]).collect();
    if source.len() <= limit + 1 || source.len() > 260 {
        return None;
    }
    let mut output = [0; MAX_LABEL_UNITS as usize + 1];
    let compacted =
        unsafe { PathCompactPathExW(output.as_mut_ptr(), source.as_ptr(), (limit + 1) as u32, 0) };
    if compacted == 0 {
        return None;
    }
    let end = output.iter().position(|&unit| unit == 0).unwrap_or(limit);
    Some(String::from_utf16_lossy(&output[..end]))
}

pub fn background(theme: Option<&Theme>, id: u8, dark: bool) -> COLORREF {
    Theme::tab_background(theme, id, dark).unwrap_or_else(|| unsafe { GetSysColor(COLOR_WINDOW) })
}

pub fn contrast(background: COLORREF) -> COLORREF {
    let r = background & 0xff;
    let g = (background >> 8) & 0xff;
    let b = (background >> 16) & 0xff;
    if 299 * r + 587 * g + 114 * b < 135_000 {
        0x00ff_ffff
    } else {
        0
    }
}

#[derive(Clone, Copy)]
pub enum FileIcon {
    File,
    Text,
    Data,
    Code,
    /// A password-protected document, whatever its type.
    Protected,
}

impl FileIcon {
    pub fn for_path(path: Option<&Path>) -> Self {
        let Some(extension) = path
            .and_then(Path::extension)
            .and_then(|value| value.to_str())
        else {
            return Self::File;
        };
        match extension.to_ascii_lowercase().as_str() {
            "txt" | "md" | "rst" | "log" => Self::Text,
            "json" | "yaml" | "yml" | "xml" | "toml" | "csv" | "ini" => Self::Data,
            "rs" | "c" | "cpp" | "h" | "hpp" | "js" | "ts" | "html" | "css" | "py" | "java"
            | "php" | "sh" | "ps1" | "sql" | "go" | "rb" | "lua" => Self::Code,
            _ => Self::File,
        }
    }

    fn style(self, dark: bool) -> (&'static str, COLORREF) {
        match self {
            Self::File => ("file", if dark { 0x00aaa4a0 } else { 0x00726a61 }),
            Self::Text => ("file-text", if dark { 0x00d9bd83 } else { 0x00a0682e }),
            Self::Data => ("file-data", if dark { 0x00acccdf } else { 0x00576f8f }),
            Self::Code => ("udl-dlg", if dark { 0x00ddb988 } else { 0x00aa673f }),
            Self::Protected => ("lucide-lock", if dark { 0x0070c4e6 } else { 0x00006aa8 }),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Decorations {
    pub selected: bool,
    pub focused: bool,
    pub close: bool,
    pub pin: Option<bool>,
    pub pinned: bool,
    pub modified: bool,
    pub file: FileIcon,
}

pub fn sidebar_background(appearance: &dark_mode::Theme) -> COLORREF {
    workbench::Palette::new(appearance).sidebar
}

pub fn sidebar_text(appearance: &dark_mode::Theme) -> COLORREF {
    workbench::Palette::new(appearance).muted
}

pub fn draw(
    item: &DRAWITEMSTRUCT,
    label: &[u16],
    dark: bool,
    high_contrast: bool,
    background: Option<COLORREF>,
    decorations: Decorations,
    dpi: u32,
) {
    let Decorations {
        selected,
        focused,
        close,
        pin,
        pinned,
        modified,
        file,
    } = decorations;
    let scale = |pixels| dpi::scale(pixels, dpi);
    let palette = workbench::Palette::appearance(dark, high_contrast);
    let hovered = tab_drag::hovered(item.hwndItem, item.itemID as usize);
    let highlighted = selected || hovered;
    let (inactive_colours,active_bar,alternate_icons)=crate::preferences::extra::with_current(|s|(s.tab_inactive_colour,s.tab_active_bar,s.tab_alternate_icons));
    let background=background.filter(|_|selected||inactive_colours);
    let (fill, text) = if high_contrast {
        unsafe {
            (
                GetSysColor(if highlighted {
                    COLOR_HIGHLIGHT
                } else {
                    COLOR_WINDOW
                }),
                GetSysColor(if highlighted {
                    COLOR_HIGHLIGHTTEXT
                } else {
                    COLOR_WINDOWTEXT
                }),
            )
        }
    } else {
        (
            if selected {
                if focused {
                    palette.selection
                } else {
                    palette.secondary
                }
            } else if hovered {
                palette.hover
            } else {
                palette.sidebar
            },
            if highlighted {
                palette.text
            } else {
                palette.muted
            },
        )
    };
    fill_rect(item.hDC, &item.rcItem, palette.sidebar);
    let body = item.rcItem;
    if high_contrast {
        fill_rect(item.hDC, &body, fill);
    } else if fill != palette.sidebar || background.is_some() {
        let highlight = crate::workbench::inset(body, scale(6), scale(1));
        crate::workbench::rounded(item.hDC, highlight, scale(5), fill, fill);
        if let Some(color) = background {
            fill_rect(
                item.hDC,
                &RECT {
                    right: highlight.left + scale(2),
                    top: highlight.top + scale(4),
                    bottom: highlight.bottom - scale(4),
                    ..highlight
                },
                color,
            );
        }
    }
    if selected&&active_bar&&!high_contrast {fill_rect(item.hDC,&RECT{right:body.left+scale(3),..body},palette.accent);}
    let icon_bounds = RECT {
        left: item.rcItem.left + scale(12),
        right: item.rcItem.left + scale(34),
        ..item.rcItem
    };
    let (file_icon, file_color) = file.style(dark);
    // The lock stays visible when the document changes; the accent colour marks the change.
    let small = modified && !matches!(file, FileIcon::Protected);
    svg_icons::draw(
        item.hDC,
        if small && !alternate_icons { "modified" } else { file_icon },
        icon_bounds,
        scale(if small { 11 } else { 16 }),
        if high_contrast {
            text
        } else if modified || (selected && focused) {
            palette.accent
        } else {
            file_color
        },
    );
    let close_bounds = close.then(|| tab_drag::button_bounds(item.rcItem, dpi, 0));
    let pin_bounds = (pinned || pin.is_some())
        .then(|| tab_drag::button_bounds(item.rcItem, dpi, i32::from(close)));
    let mut text_rect = RECT {
        left: item.rcItem.left + scale(38),
        right: pin_bounds
            .or(close_bounds)
            .map_or(body.right, |rect| rect.left)
            - scale(4),
        ..item.rcItem
    };
    if let Some(bounds) = close_bounds {
        svg_icons::draw(item.hDC, "lucide-x", bounds, scale(13), text);
    }
    if let Some(bounds) = pin_bounds {
        svg_icons::draw(
            item.hDC,
            if pinned {
                "lucide-pin-filled"
            } else {
                "lucide-pin"
            },
            bounds,
            scale(13),
            text,
        );
    }
    unsafe {
        let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0);
        let font = if font == 0 {
            GetStockObject(DEFAULT_GUI_FONT)
        } else {
            font as _
        };
        let previous_font = SelectObject(item.hDC, font);
        let previous_mode = SetBkMode(item.hDC, TRANSPARENT as i32);
        let previous_color = SetTextColor(item.hDC, text);
        if text_rect.right > text_rect.left && text_rect.bottom > text_rect.top {
            DrawTextW(
                item.hDC,
                label.as_ptr(),
                label.len() as i32,
                &mut text_rect,
                DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
        if item.itemState & ODS_FOCUS != 0
            && windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == item.hwndItem
        {
            DrawFocusRect(item.hDC, &body);
        }
        SetTextColor(item.hDC, previous_color);
        SetBkMode(item.hDC, previous_mode);
        SelectObject(item.hDC, previous_font);
    }
}

fn fill_rect(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        let previous = SetDCBrushColor(dc, color);
        FillRect(dc, rect, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, previous);
    }
}
