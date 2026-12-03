use std::ptr::{null, null_mut};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            ClientToScreen, DC_BRUSH, FrameRect, GetDC, GetStockObject, HDC, ReleaseDC,
            SetDCBrushColor,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::workbench::Palette;

const DIALOG_TIPS: *const u16 = w!("notex.DialogTooltips");
const TIP_BORDER: *const u16 = w!("notex.TooltipBorder");

#[derive(Clone, Copy)]
pub struct Tooltips {
    window: HWND,
    owner: HWND,
}

impl Tooltips {
    pub fn new(owner: HWND, instance: HINSTANCE) -> Self {
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_ALWAYSTIP,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        if !window.is_null() {
            unsafe {
                SetWindowTheme(window, w!(""), w!(""));
                SetWindowSubclass(window, Some(tip_frame), 1, 0);
                SetWindowPos(
                    window,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        Self { window, owner }
    }

    fn tool(self, id: usize, flags: u32, rect: RECT, text: *const u16) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: flags,
            hwnd: self.owner,
            uId: id,
            rect,
            lpszText: text.cast_mut(),
            ..Default::default()
        }
    }

    fn send(self, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if self.window.is_null() {
            0
        } else {
            unsafe { SendMessageW(self.window, message, wparam, lparam) }
        }
    }

    pub fn add_button(self, button: HWND, text: *const u16) {
        let mut tool = self.tool(button as usize, TTF_IDISHWND, RECT::default(), null());
        if self.send(TTM_GETTOOLINFOW, 0, (&raw mut tool) as LPARAM) == 0 {
            // Query with a null destination buffer, then create the complete tool.
            let tool = self.tool(
                button as usize,
                TTF_IDISHWND | TTF_SUBCLASS | TTF_TRANSPARENT,
                RECT::default(),
                text,
            );
            self.send(TTM_ADDTOOLW, 0, (&raw const tool) as LPARAM);
        }
    }

    pub fn set_button_label(self, button: HWND, text: *const u16) {
        let tool = self.tool(
            button as usize,
            TTF_IDISHWND | TTF_SUBCLASS | TTF_TRANSPARENT,
            RECT::default(),
            text,
        );
        self.send(TTM_UPDATETIPTEXTW, 0, (&raw const tool) as LPARAM);
    }

    pub fn add_region(self, id: usize, rect: RECT, text: *const u16) {
        let tool = self.tool(id, TTF_TRANSPARENT, rect, text);
        self.send(TTM_ADDTOOLW, 0, (&raw const tool) as LPARAM);
    }

    pub fn remove_region(self, id: usize) {
        self.send(TTM_POP, 0, 0);
        let tool = self.tool(id, 0, RECT::default(), null());
        self.send(TTM_DELTOOLW, 0, (&raw const tool) as LPARAM);
    }

    pub fn relay_motion(self, wparam: WPARAM, lparam: LPARAM, mut point: POINT) {
        unsafe { ClientToScreen(self.owner, &mut point) };
        let message = MSG {
            hwnd: self.owner,
            message: WM_MOUSEMOVE,
            wParam: wparam,
            lParam: lparam,
            time: unsafe { GetMessageTime() } as u32,
            pt: point,
        };
        self.send(TTM_RELAYEVENT, 0, (&raw const message) as LPARAM);
    }

    pub fn appearance(self, palette: Palette) {
        self.send(TTM_SETTIPBKCOLOR, palette.control as usize, 0);
        self.send(TTM_SETTIPTEXTCOLOR, palette.text as usize, 0);
        if !self.window.is_null() {
            unsafe { SetPropW(self.window, TIP_BORDER, (palette.border as usize + 1) as _) };
        }
    }

    pub fn destroy(self) {
        if !self.window.is_null() {
            unsafe { DestroyWindow(self.window) };
        }
    }
}

unsafe extern "system" fn tip_frame(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            RemovePropW(window, TIP_BORDER);
            RemoveWindowSubclass(window, Some(tip_frame), subclass);
        }
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if matches!(message, WM_PAINT | WM_PRINTCLIENT) {
        let color = unsafe { GetPropW(window, TIP_BORDER) } as usize;
        let mut bounds = RECT::default();
        if color != 0 && unsafe { GetClientRect(window, &mut bounds) } != 0 {
            let dc = if message == WM_PAINT {
                unsafe { GetDC(window) }
            } else {
                wparam as HDC
            };
            if !dc.is_null() {
                unsafe {
                    let previous = SetDCBrushColor(dc, (color - 1) as u32);
                    FrameRect(dc, &bounds, GetStockObject(DC_BRUSH));
                    SetDCBrushColor(dc, previous);
                    if message == WM_PAINT {
                        ReleaseDC(window, dc);
                    }
                }
            }
        }
    }
    result
}

pub fn apply_buttons(owner: HWND, palette: Palette) {
    if owner.is_null() {
        return;
    }
    unsafe extern "system" fn register(button: HWND, lparam: LPARAM) -> i32 {
        let mut class = [0u16; 16];
        let len = unsafe { GetClassNameW(button, class.as_mut_ptr(), class.len() as i32) } as usize;
        let style = unsafe { GetWindowLongW(button, GWL_STYLE) };
        if "Button".encode_utf16().eq(class[..len].iter().copied())
            && (matches!(
                style & BS_TYPEMASK,
                BS_PUSHBUTTON
                    | BS_DEFPUSHBUTTON
                    | BS_OWNERDRAW
                    | BS_SPLITBUTTON
                    | BS_DEFSPLITBUTTON
            ) || style & BS_PUSHLIKE != 0)
            && unsafe { GetWindowTextLengthW(button) } != 0
        {
            let tips = unsafe { *(lparam as *const Tooltips) };
            tips.add_button(button, (-1isize) as *const u16);
        }
        1
    }
    let mut window = unsafe { GetPropW(owner, DIALOG_TIPS) };
    if window.is_null() {
        window = Tooltips::new(owner, unsafe { GetModuleHandleW(null()) }).window;
        if window.is_null() {
            return;
        }
        if unsafe { SetWindowSubclass(owner, Some(button_names), 1, window as usize) } == 0 {
            unsafe { DestroyWindow(window) };
            return;
        }
        if unsafe { SetPropW(owner, DIALOG_TIPS, window) } == 0 {
            unsafe {
                RemoveWindowSubclass(owner, Some(button_names), 1);
                DestroyWindow(window);
            }
            return;
        }
    }
    let tips = Tooltips { window, owner };
    tips.appearance(palette);
    unsafe { EnumChildWindows(owner, Some(register), (&raw const tips) as LPARAM) };
}

unsafe extern "system" fn button_names(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    tooltip: usize,
) -> LRESULT {
    if message == WM_NOTIFY && lparam != 0 {
        let header = unsafe { &*(lparam as *const NMHDR) };
        if header.hwndFrom as usize == tooltip && header.code == TTN_GETDISPINFOW {
            let info = unsafe { &mut *(lparam as *mut NMTTDISPINFOW) };
            unsafe {
                GetWindowTextW(
                    info.hdr.idFrom as HWND,
                    info.szText.as_mut_ptr(),
                    info.szText.len() as i32,
                )
            };
            info.lpszText = info.szText.as_mut_ptr();
            return 0;
        }
    } else if message == WM_NCDESTROY {
        unsafe {
            RemovePropW(window, DIALOG_TIPS);
            RemoveWindowSubclass(window, Some(button_names), subclass);
        }
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
