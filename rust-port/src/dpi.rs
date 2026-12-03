use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DEFAULT_CHARSET, DEFAULT_GUI_FONT, DeleteObject, GetDC, GetDeviceCaps,
    GetStockObject, HFONT, LOGPIXELSX, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::WindowsAndMessaging::{AdjustWindowRectEx, SendMessageW, WM_SETFONT};
use windows_sys::core::w;

pub const BASE_DPI: u32 = 96;

pub struct Metrics {
    dpi: u32,
    font: HFONT,
}

impl Metrics {
    pub fn for_window(window: HWND) -> Self {
        Self::new(window_dpi(window))
    }

    pub fn new(dpi: u32) -> Self {
        let dpi = dpi.clamp(48, 960);
        let font = unsafe {
            CreateFontW(
                -scale(crate::ui_design::BODY_PX, dpi),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                u32::from(DEFAULT_CHARSET),
                0,
                0,
                5,
                0,
                w!("Segoe UI"),
            )
        };
        Self { dpi, font }
    }

    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn scale(&self, pixels_at_96_dpi: i32) -> i32 {
        scale(pixels_at_96_dpi, self.dpi)
    }

    pub fn apply_font(&self, window: HWND) {
        let font = if self.font.is_null() {
            (unsafe { GetStockObject(DEFAULT_GUI_FONT) }) as HFONT
        } else {
            self.font
        };
        if unsafe { SendMessageW(window, windows_sys::Win32::UI::WindowsAndMessaging::WM_GETFONT, 0, 0) } != font as isize {
            unsafe { SendMessageW(window, WM_SETFONT, font as usize, 1) };
        }
    }

    /// UI controls borrow the App-owned font. Document and preview renderers
    /// keep their own configured fonts and are deliberately excluded.
    pub fn apply_child_fonts(&self, parent: HWND) {
        unsafe extern "system" fn each(window: HWND, data: isize) -> i32 {
            let metrics=unsafe{&*(data as *const Metrics)};
            let mut name=[0u16;64];
            let n=unsafe{windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(window,name.as_mut_ptr(),name.len() as i32)};
            let class=String::from_utf16_lossy(&name[..n.max(0) as usize]).to_ascii_lowercase();
            if matches!(class.as_str(),"button"|"static"|"edit"|"combobox"|"listbox"|"systreeview32"|"syslistview32"|"sysheader32"|"systabcontrol32") {
                metrics.apply_font(window);
            }
            1
        }
        if !parent.is_null() {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::EnumChildWindows(parent,Some(each),self as *const Self as isize); }
        }
    }
}

impl Drop for Metrics {
    fn drop(&mut self) {
        if !self.font.is_null() {
            unsafe { DeleteObject(self.font) };
        }
    }
}

pub fn scale(pixels_at_96_dpi: i32, dpi: u32) -> i32 {
    ((i64::from(pixels_at_96_dpi) * i64::from(dpi) + 48) / i64::from(BASE_DPI)) as i32
}

pub fn window_dpi(window: HWND) -> u32 {
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll"));
        if !user32.is_null()
            && let Some(get_dpi) = GetProcAddress(user32, c"GetDpiForWindow".as_ptr().cast())
        {
            let get_dpi: unsafe extern "system" fn(HWND) -> u32 = std::mem::transmute(get_dpi);
            let dpi = get_dpi(window);
            if dpi != 0 {
                return dpi;
            }
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return BASE_DPI;
        }
        let dpi = GetDeviceCaps(screen, LOGPIXELSX as i32);
        ReleaseDC(null_mut(), screen);
        u32::try_from(dpi)
            .ok()
            .filter(|&dpi| dpi != 0)
            .unwrap_or(BASE_DPI)
    }
}

pub fn adjust_window_frame(bounds: &mut RECT, style: u32, extended: u32, dpi: u32) -> bool {
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll"));
        if !user32.is_null()
            && let Some(adjust) =
                GetProcAddress(user32, c"AdjustWindowRectExForDpi".as_ptr().cast())
        {
            let adjust: unsafe extern "system" fn(*mut RECT, u32, i32, u32, u32) -> i32 =
                std::mem::transmute(adjust);
            adjust(bounds, style, 0, extended, dpi) != 0
        } else {
            AdjustWindowRectEx(bounds, style, 0, extended) != 0
        }
    }
}
