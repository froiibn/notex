//! What the platform asks the system about the cursor, the monitors and the user's
//! cursor settings. Tests replace the answers (`test_support::FakeScreen`), because they
//! must not move the user's mouse and the PC they run on may have a single monitor.

use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_DWORD, REG_NONE};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[cfg(test)]
use super::test_support::fake_screen;

pub fn cursor_pos() -> POINT {
    try_cursor_pos().unwrap_or_default()
}

/// The position of the cursor, which the system does not tell on another desktop than
/// the one for input.
pub fn try_cursor_pos() -> Option<POINT> {
    #[cfg(test)]
    if let Some(cursor) = fake_screen(|screen| screen.cursor) {
        return Some(cursor);
    }
    let mut pt = POINT::default();
    (unsafe { GetCursorPos(&mut pt) } != 0).then_some(pt)
}

/// The monitor nearest to a rectangle.
pub fn monitor_from_rect(rc: &RECT) -> HMONITOR {
    #[cfg(test)]
    if let Some(monitor) = fake_screen(|screen| screen.monitor_from_rect(rc)) {
        return monitor;
    }
    unsafe { MonitorFromRect(rc, MONITOR_DEFAULTTONEAREST) }
}

/// The monitor nearest to a point.
pub fn monitor_from_point(pt: POINT) -> HMONITOR {
    #[cfg(test)]
    if let Some(monitor) = fake_screen(|screen| screen.monitor_from_point(pt)) {
        return monitor;
    }
    unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) }
}

/// The part of a monitor that windows may cover.
pub fn monitor_work_area(monitor: HMONITOR) -> Option<RECT> {
    #[cfg(test)]
    if let Some(work_area) = fake_screen(|screen| screen.work_area(monitor)) {
        return work_area;
    }
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    (unsafe { GetMonitorInfoW(monitor, &mut mi) } != 0).then_some(mi.rcWork)
}

/// A key below HKEY_CURRENT_USER opened for reading.
pub struct UserKey(HKEY);

impl UserKey {
    /// `sub_key` is a literal made with `w!`.
    pub fn open(sub_key: PCWSTR) -> Option<Self> {
        let mut key: HKEY = std::ptr::null_mut();
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub_key, 0, KEY_QUERY_VALUE, &mut key) };
        if status == ERROR_SUCCESS { Some(Self(key)) } else { None }
    }

    /// `RegGetDWORD`: a value, if it exists and is a number. `name` is a literal
    /// made with `w!`.
    pub fn dword(&self, name: PCWSTR) -> Option<u32> {
        #[cfg(test)]
        if let Some(value) = fake_screen(|screen| screen.setting(name)) {
            return value;
        }
        let mut value = 0u32;
        let mut kind = REG_NONE;
        let mut size = size_of::<u32>() as u32;
        let status = unsafe { RegQueryValueExW(self.0, name, std::ptr::null(), &mut kind, (&raw mut value).cast(), &mut size) };
        (status == ERROR_SUCCESS && kind == REG_DWORD).then_some(value)
    }
}

impl Drop for UserKey {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}
