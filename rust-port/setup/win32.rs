//! The Win32 declarations the setup wizard uses. Setup is built by rustc alone,
//! without crates, so it declares what it calls.
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use std::ffi::c_void;

pub type H = *mut c_void;
pub type WndProc = unsafe extern "system" fn(H, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: Option<WndProc>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: H,
    pub hIcon: H,
    pub hCursor: H,
    pub hbrBackground: H,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: H,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: H,
    pub message: u32,
    pub wParam: usize,
    pub lParam: isize,
    pub time: u32,
    pub pt: [i32; 2],
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: H,
    pub fErase: i32,
    pub rcPaint: RECT,
    pub fRestore: i32,
    pub fIncUpdate: i32,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: u32,
}

#[repr(C)]
pub struct BROWSEINFOW {
    pub hwndOwner: H,
    pub pidlRoot: *const c_void,
    pub pszDisplayName: *mut u16,
    pub lpszTitle: *const u16,
    pub ulFlags: u32,
    pub lpfn: usize,
    pub lParam: isize,
    pub iImage: i32,
}

#[repr(C)]
pub struct HIGHCONTRASTW {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub lpszDefaultScheme: *mut u16,
}

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_SETICON: u32 = 0x0080;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_SYSCOLORCHANGE: u32 = 0x0015;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_PRINTCLIENT: u32 = 0x0318;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_APP: u32 = 0x8000;
pub const DM_GETDEFID: u32 = 0x0400;
pub const DC_HASDEFID: usize = 0x534B;
pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_SETREADONLY: u32 = 0x00CF;
pub const PBM_SETMARQUEE: u32 = 0x040A;
pub const BN_CLICKED: usize = 0;
pub const EN_CHANGE: usize = 0x0300;

pub const WS_OVERLAPPED: u32 = 0;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_GROUP: u32 = 0x0002_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_EX_CLIENTEDGE: u32 = 0x0200;
pub const WS_EX_CONTROLPARENT: u32 = 0x0001_0000;
pub const BS_PUSHBUTTON: u32 = 0;
pub const BS_DEFPUSHBUTTON: u32 = 1;
pub const BS_AUTOCHECKBOX: u32 = 3;
pub const BS_AUTORADIOBUTTON: u32 = 9;
pub const BS_MULTILINE: u32 = 0x2000;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_READONLY: u32 = 0x0800;
pub const SS_NOPREFIX: u32 = 0x0080;
pub const PBS_MARQUEE: u32 = 0x08;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SC_CLOSE: u32 = 0xF060;
pub const MF_BYCOMMAND: u32 = 0;
pub const MF_GRAYED: u32 = 1;
pub const MF_ENABLED: u32 = 0;
pub const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
pub const GWLP_USERDATA: i32 = -21;
pub const IMAGE_ICON: u32 = 1;
pub const ICON_SMALL: usize = 0;
pub const ICON_BIG: usize = 1;
pub const DI_NORMAL: u32 = 3;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_END_ELLIPSIS: u32 = 0x8000;
pub const DT_NOPREFIX: u32 = 0x0800;
pub const TRANSPARENT: i32 = 1;
pub const IDC_ARROW: usize = 32512;
pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;
pub const IDYES: i32 = 6;
pub const MB_YESNO: u32 = 0x0004;
pub const MB_ICONQUESTION: u32 = 0x0020;
pub const MB_ICONWARNING: u32 = 0x0030;
pub const MB_DEFBUTTON2: u32 = 0x0100;
pub const COLOR_WINDOW: i32 = 5;
pub const COLOR_WINDOWTEXT: i32 = 8;
pub const COLOR_BTNFACE: i32 = 15;
pub const COLOR_BTNSHADOW: i32 = 16;
pub const COLOR_GRAYTEXT: i32 = 17;
pub const SPI_GETHIGHCONTRAST: u32 = 0x0042;
pub const HCF_HIGHCONTRASTON: u32 = 1;
pub const ICC_PROGRESS_CLASS: u32 = 0x0020;
pub const ICC_STANDARD_CLASSES: u32 = 0x4000;
pub const COINIT_APARTMENTTHREADED: u32 = 2;
pub const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
pub const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
pub const HKEY_LOCAL_MACHINE: H = 0x8000_0002_usize as H;
pub const RRF_RT_REG_SZ: u32 = 0x0002;
pub const RRF_SUBKEY_WOW6464KEY: u32 = 0x0001_0000;

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(class: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex_style: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, width: i32,
        height: i32, parent: H, menu: H, instance: H, param: *const c_void,
    ) -> H;
    pub fn DefWindowProcW(window: H, message: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(message: *mut MSG, window: H, first: u32, last: u32) -> i32;
    pub fn TranslateMessage(message: *const MSG) -> i32;
    pub fn DispatchMessageW(message: *const MSG) -> isize;
    pub fn IsDialogMessageW(window: H, message: *mut MSG) -> i32;
    pub fn PostQuitMessage(code: i32);
    pub fn PostMessageW(window: H, message: u32, w: usize, l: isize) -> i32;
    pub fn SendMessageW(window: H, message: u32, w: usize, l: isize) -> isize;
    pub fn ShowWindow(window: H, command: i32) -> i32;
    pub fn DestroyWindow(window: H) -> i32;
    pub fn SetWindowTextW(window: H, text: *const u16) -> i32;
    pub fn GetWindowTextW(window: H, text: *mut u16, size: i32) -> i32;
    pub fn GetWindowTextLengthW(window: H) -> i32;
    pub fn EnableWindow(window: H, enable: i32) -> i32;
    pub fn SetWindowPos(window: H, after: H, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    pub fn GetClientRect(window: H, rect: *mut RECT) -> i32;
    pub fn InvalidateRect(window: H, rect: *const RECT, erase: i32) -> i32;
    pub fn BeginPaint(window: H, paint: *mut PAINTSTRUCT) -> H;
    pub fn EndPaint(window: H, paint: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(dc: H, rect: *const RECT, brush: H) -> i32;
    pub fn DrawTextW(dc: H, text: *const u16, count: i32, rect: *mut RECT, format: u32) -> i32;
    pub fn DrawIconEx(dc: H, x: i32, y: i32, icon: H, width: i32, height: i32, step: u32, brush: H, flags: u32) -> i32;
    pub fn LoadImageW(instance: H, name: *const u16, kind: u32, width: i32, height: i32, flags: u32) -> H;
    pub fn LoadCursorW(instance: H, name: *const u16) -> H;
    pub fn DestroyIcon(icon: H) -> i32;
    pub fn GetDpiForWindow(window: H) -> u32;
    pub fn AdjustWindowRectExForDpi(rect: *mut RECT, style: u32, menu: i32, ex_style: u32, dpi: u32) -> i32;
    pub fn MonitorFromWindow(window: H, flags: u32) -> H;
    pub fn GetMonitorInfoW(monitor: H, info: *mut MONITORINFO) -> i32;
    pub fn SetWindowLongPtrW(window: H, index: i32, value: isize) -> isize;
    pub fn GetWindowLongPtrW(window: H, index: i32) -> isize;
    pub fn SetFocus(window: H) -> H;
    pub fn SetForegroundWindow(window: H) -> i32;
    pub fn GetSystemMenu(window: H, revert: i32) -> H;
    pub fn EnableMenuItem(menu: H, item: u32, flags: u32) -> i32;
    pub fn GetSysColor(index: i32) -> u32;
    pub fn GetSysColorBrush(index: i32) -> H;
    pub fn SystemParametersInfoW(action: u32, parameter: u32, value: *mut c_void, ini: u32) -> i32;
    pub fn MessageBoxW(owner: H, text: *const u16, title: *const u16, style: u32) -> i32;
    pub fn IsWindowVisible(window: H) -> i32;
    pub fn IsWindowEnabled(window: H) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateFontW(
        height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: u32,
        underline: u32, strike: u32, charset: u32, precision: u32, clip: u32, quality: u32,
        pitch: u32, face: *const u16,
    ) -> H;
    pub fn CreateSolidBrush(color: u32) -> H;
    pub fn DeleteObject(object: H) -> i32;
    pub fn SelectObject(dc: H, object: H) -> H;
    pub fn SetTextColor(dc: H, color: u32) -> u32;
    pub fn SetBkColor(dc: H, color: u32) -> u32;
    pub fn SetBkMode(dc: H, mode: i32) -> i32;
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: u32,
    pub dwICC: u32,
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub fn InitCommonControlsEx(init: *const INITCOMMONCONTROLSEX) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn SHBrowseForFolderW(info: *const BROWSEINFOW) -> *mut c_void;
    pub fn SHGetPathFromIDListW(list: *const c_void, path: *mut u16) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *const c_void, flags: u32) -> i32;
    pub fn CoTaskMemFree(memory: *const c_void);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetDiskFreeSpaceExW(path: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    pub fn GetUserDefaultUILanguage() -> u16;
    pub fn GetWindowsDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(
        key: H, subkey: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}

pub fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.as_ref().encode_wide().chain([0]).collect()
}

pub const fn rgb(value: u32) -> u32 {
    ((value & 0xff) << 16) | (value & 0xff00) | ((value >> 16) & 0xff)
}

/// A REG_SZ value from the 64-bit view of HKEY_LOCAL_MACHINE.
pub fn machine_string(subkey: &str, value: Option<&str>) -> Option<String> {
    let subkey = wide(subkey);
    let value = value.map(wide);
    let value_ptr = value.as_ref().map_or(std::ptr::null(), |value| value.as_ptr());
    let mut buffer = vec![0u16; 2048];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value_ptr,
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]).trim_end_matches('\0').to_owned())
}
