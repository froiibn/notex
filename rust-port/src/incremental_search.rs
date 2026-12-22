use serde::{Deserialize, Serialize};
use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DC_BRUSH, DEFAULT_GUI_FONT, GetStockObject, HDC, InvalidateRect, SetBkColor, SetDCBrushColor,
    SetTextColor,
};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, CheckDlgButton, EM_SETLIMITTEXT, EM_SETSEL, IsDlgButtonChecked,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

pub const TOGGLE: u16 = 43011;
pub const UPDATE: u16 = 9110;
pub const NEXT: u16 = 9111;
pub const PREVIOUS: u16 = 9112;
pub const CLOSE: u16 = 9113;
pub const MOVE: u16 = 9114;

const TEXT: i32 = 1711;
const NEXT_CONTROL: i32 = 1712;
const PREVIOUS_CONTROL: i32 = 1713;
const CASE: i32 = 1714;
const HIGHLIGHT: i32 = 1715;
const COUNT: i32 = 1716;
const POSITION: i32 = 1717;
const STATUS: i32 = 1718;
const MAX_QUERY: usize = 4096;
const SS_CENTERIMAGE: u32 = 0x0200;
const NO_MATCH: PCWSTR = w!("notex.IncrementalNoMatch");

pub struct Options {
    pub text: String,
    pub match_case: bool,
    pub highlight: bool,
    pub count: bool,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub match_case: bool,
    pub highlight: bool,
    pub count: bool,
    pub top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            match_case: false,
            highlight: false,
            count: true,
            top: false,
        }
    }
}

pub struct IncrementalSearch {
    window: HWND,
    open: bool,
    top: bool,
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

impl IncrementalSearch {
    pub fn create(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let template = Template {
            header: DLGTEMPLATE {
                style: WS_CHILD | WS_CLIPCHILDREN | DS_CONTROL as u32,
                ..Default::default()
            },
            menu: 0,
            class: 0,
            title: 0,
        };
        let window = unsafe {
            CreateDialogIndirectParamW(instance, &template.header, owner, Some(dialog_proc), 0)
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let created = (|| -> io::Result<()> {
            let button = w!("BUTTON");
            let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
            let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
            let controls: [(i32, PCWSTR, PCWSTR, u32); 9] = [
                (
                    TEXT,
                    w!("EDIT"),
                    w!(""),
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                ),
                (PREVIOUS_CONTROL, button, w!("Previous"), WS_TABSTOP),
                (NEXT_CONTROL, button, w!("Next"), WS_TABSTOP),
                (CASE, button, w!("Match case"), check),
                (HIGHLIGHT, button, w!("Highlight all"), check),
                (COUNT, button, w!("Count"), check),
                (STATUS, w!("STATIC"), w!(""), SS_CENTERIMAGE),
                (
                    POSITION,
                    button,
                    w!("Move search bar"),
                    WS_TABSTOP | BS_ICON as u32,
                ),
                (
                    IDCANCEL,
                    button,
                    w!("Close incremental search"),
                    WS_TABSTOP | BS_ICON as u32,
                ),
            ];
            for (id, class, label, style) in controls {
                let control = unsafe {
                    CreateWindowExW(
                        0,
                        class,
                        label,
                        WS_CHILD | WS_VISIBLE | style,
                        0,
                        0,
                        1,
                        1,
                        window,
                        id as usize as HMENU,
                        instance,
                        null_mut(),
                    )
                };
                if control.is_null() {
                    return Err(io::Error::last_os_error());
                }
                unsafe { SendMessageW(control, WM_SETFONT, font as usize, 0) };
                if id == POSITION {
                    crate::svg_icons::up_button(control);
                }
                if id == IDCANCEL {
                    crate::svg_icons::close_button(control);
                }
            }
            unsafe {
                SendDlgItemMessageW(window, TEXT, EM_SETLIMITTEXT, MAX_QUERY, 0);
                CheckDlgButton(window, COUNT, BST_CHECKED);
            }
            Ok(())
        })();
        if let Err(error) = created {
            unsafe { DestroyWindow(window) };
            return Err(error);
        }
        Ok(Self {
            window,
            open: false,
            top: false,
        })
    }

    pub fn dialog(&self) -> HWND {
        if self.open && unsafe { IsWindowVisible(self.window) } != 0 {
            self.window
        } else {
            null_mut()
        }
    }

    pub fn tooltip_appearance(&self, palette: crate::workbench::Palette) {
        crate::dark_mode::style_content_surface(self.window);
        crate::tooltips::apply_buttons(self.window, palette);
    }

    pub fn apply_font(&self,metrics:&crate::dpi::Metrics) {
        metrics.apply_child_fonts(self.window);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn input_focused(&self) -> bool {
        unsafe { GetFocus() == GetDlgItem(self.window, TEXT) }
    }

    pub fn focus(&self) {
        unsafe {
            let input = GetDlgItem(self.window, TEXT);
            SetFocus(input);
            SendMessageW(input, EM_SETSEL, 0, -1);
        }
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn apply_settings(&mut self, settings: Settings) {
        self.top = settings.top;
        unsafe {
            for (id, enabled) in [
                (CASE, settings.match_case),
                (HIGHLIGHT, settings.highlight),
                (COUNT, settings.count),
            ] {
                CheckDlgButton(self.window, id, if enabled { BST_CHECKED } else { 0 });
            }
            SetDlgItemTextW(
                self.window,
                POSITION,
                if self.top { w!("↓") } else { w!("↑") },
            )
        };
    }

    pub fn settings(&self) -> Settings {
        let checked = |id| unsafe { IsDlgButtonChecked(self.window, id) == BST_CHECKED };
        Settings {
            match_case: checked(CASE),
            highlight: checked(HIGHLIGHT),
            count: checked(COUNT),
            top: self.top,
        }
    }

    pub fn layout(
        &self,
        mut area: RECT,
        status_height: i32,
        dpi: u32,
        hidden: bool,
    ) -> (RECT, i32) {
        if !self.open || hidden {
            unsafe { ShowWindow(self.window, SW_HIDE) };
            return (area, 0);
        }
        let scale = |value| value * (dpi as i32) / 96;
        let width = (area.right - area.left).max(0);
        let height = scale(29).min((area.bottom - area.top - status_height).max(0));
        let y = if self.top {
            area.top
        } else {
            area.bottom - status_height - height
        };
        unsafe {
            MoveWindow(self.window, area.left, y, width, height, 1);
            ShowWindow(self.window, SW_SHOWNA);
        }
        let padding = scale(4);
        let item_height = (height - 2 * padding).max(0);
        let mut left = padding;
        let available = (width - 2 * padding).max(0);
        let query_width = (available - scale(505)).clamp(scale(60), scale(400));
        for (id, size) in [
            (TEXT, query_width),
            (PREVIOUS_CONTROL, scale(59)),
            (NEXT_CONTROL, scale(47)),
            (CASE, scale(118)),
            (HIGHLIGHT, scale(86)),
            (COUNT, scale(60)),
            (STATUS, (available - query_width - scale(425)).max(0)),
            (POSITION, scale(25)),
            (IDCANCEL, scale(25)),
        ] {
            let size = size.min((width - left).max(0));
            unsafe {
                MoveWindow(
                    GetDlgItem(self.window, id),
                    left,
                    padding,
                    size,
                    item_height,
                    1,
                )
            };
            left += size;
        }
        if self.top {
            area.top += height;
            (area, 0)
        } else {
            area.bottom -= height;
            (area, height)
        }
    }

    pub fn options(&self) -> io::Result<Options> {
        let mut text = [0u16; MAX_QUERY + 1];
        let used =
            unsafe { GetDlgItemTextW(self.window, TEXT, text.as_mut_ptr(), text.len() as i32) };
        let settings = self.settings();
        Ok(Options {
            text: String::from_utf16(&text[..used as usize]).map_err(io::Error::other)?,
            match_case: settings.match_case,
            highlight: settings.highlight,
            count: settings.count,
        })
    }

    pub fn feedback(&self, text: &str) {
        let wide: Vec<u16> = crate::ui_text::tr(text).encode_utf16().chain([0]).collect();
        unsafe {
            if text == "No matches" {
                SetPropW(self.window, NO_MATCH, std::ptr::dangling_mut());
            } else {
                RemovePropW(self.window, NO_MATCH);
            }
            SetDlgItemTextW(self.window, STATUS, wide.as_ptr());
            InvalidateRect(GetDlgItem(self.window, TEXT), std::ptr::null(), 1);
        }
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if message == WM_CTLCOLOREDIT
        && lparam as HWND == unsafe { GetDlgItem(window, TEXT) }
        && !unsafe { GetPropW(window, NO_MATCH) }.is_null()
    {
        let dc = wparam as HDC;
        const NO_MATCH_BACKGROUND: u32 = 0x00d8_d8ff;
        unsafe {
            SetTextColor(dc, 0);
            SetBkColor(dc, NO_MATCH_BACKGROUND);
            SetDCBrushColor(dc, NO_MATCH_BACKGROUND);
            return GetStockObject(DC_BRUSH) as isize;
        }
    }
    if message == WM_NCDESTROY {
        unsafe { RemovePropW(window, NO_MATCH) };
    }
    if message != WM_COMMAND {
        return 0;
    }
    let command = match i32::from(wparam as u16) {
        IDCANCEL => CLOSE,
        IDOK if unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0 => PREVIOUS,
        IDOK | NEXT_CONTROL => NEXT,
        PREVIOUS_CONTROL => PREVIOUS,
        CASE | HIGHLIGHT | COUNT => UPDATE,
        TEXT if (wparam >> 16) as u16 == EN_CHANGE as u16 => UPDATE,
        POSITION => MOVE,
        _ => return 0,
    };
    unsafe { PostMessageW(GetParent(window), WM_COMMAND, command.into(), 0) };
    1
}
