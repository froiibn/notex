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

use crate::{dark_mode, dpi, editor::Theme, svg_icons, tab_drag, ui_design, workbench};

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

    fn glyph(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Text => "file-text",
            Self::Data => "file-data",
            Self::Code => "udl-dlg",
            Self::Protected => "lock",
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
    ui_design::sidebar(workbench::Palette::new(appearance)).label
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
    let sidebar = ui_design::sidebar(palette);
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
            if selected && focused {
                sidebar.active
            } else if highlighted {
                sidebar.hover
            } else {
                palette.sidebar
            },
            if selected {
                palette.text
            } else {
                sidebar.text
            },
        )
    };
    fill_rect(item.hDC, &item.rcItem, palette.sidebar);
    let body = item.rcItem;
    let keyboard = item.itemState & ODS_FOCUS != 0
        && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == item.hwndItem;
    if high_contrast {
        fill_rect(item.hDC, &body, fill);
    } else {
        let highlight = workbench::inset(body, scale(ui_design::SIDEBAR_INSET), scale(1));
        if highlighted || keyboard {
            workbench::sidebar_highlight(item.hDC, highlight, fill, keyboard.then_some(palette.accent), dpi);
        }
        // The color the user gave the document, or the optional mark of the active one.
        if let Some(color) = background.or((selected && active_bar).then_some(palette.accent)) {
            let mark = workbench::inset(highlight, scale(2), (highlight.bottom - highlight.top - scale(14)) / 2);
            fill_rect(item.hDC, &RECT { right: mark.left + scale(3), ..mark }, color);
        }
    }
    let icon_bounds = RECT {
        left: item.rcItem.left + scale(ui_design::SIDEBAR_ICON),
        right: item.rcItem.left + scale(ui_design::SIDEBAR_ICON + 22),
        ..item.rcItem
    };
    // The lock stays visible when the document changes; the accent colour marks the change.
    let small = modified && !matches!(file, FileIcon::Protected);
    svg_icons::draw(
        item.hDC,
        if small && !alternate_icons { "modified" } else { file.glyph() },
        icon_bounds,
        scale(if small { 11 } else { 17 }),
        if high_contrast {
            text
        } else if modified {
            palette.accent
        } else if matches!(file, FileIcon::Protected) {
            if dark { 0x0070c4e6 } else { 0x00006aa8 }
        } else if selected {
            palette.text
        } else {
            sidebar.icon
        },
    );
    let action = if high_contrast { text } else { sidebar.icon };
    let close_bounds = close.then(|| tab_drag::button_bounds(item.rcItem, dpi, 0));
    let pin_bounds = (pinned || pin.is_some())
        .then(|| tab_drag::button_bounds(item.rcItem, dpi, i32::from(close)));
    let mut text_rect = RECT {
        left: item.rcItem.left + scale(ui_design::SIDEBAR_TEXT),
        right: pin_bounds
            .or(close_bounds)
            .map_or(body.right, |rect| rect.left)
            - scale(4),
        ..item.rcItem
    };
    if let Some(bounds) = close_bounds {
        svg_icons::draw(item.hDC, "lucide-x", bounds, scale(13), action);
    }
    if let Some(bounds) = pin_bounds {
        svg_icons::draw(
            item.hDC,
            if pinned {
                "pin-filled"
            } else {
                "pin"
            },
            bounds,
            scale(13),
            action,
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
        if high_contrast && keyboard {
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
