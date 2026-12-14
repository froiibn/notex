//! `Window` and `Menu` of PlatWin.cxx.

use std::cell::Cell;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect, HMONITOR};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, DestroyWindow, GetClientRect, GetWindowLongW, GetWindowRect, SetWindowPos, ShowWindow, SystemParametersInfoW,
    GWL_STYLE, HMENU, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, TPM_RIGHTBUTTON, WS_POPUP,
};

use super::super::geometry::{trunc_i32, PRectangle, Point};
use super::super::platform_window::{Cursor, PopUpMenu, Window};
use super::super::surface::WindowId;
use super::cursor::choose_cursor;
use super::scintilla_win::system;
use super::screen::{monitor_from_point, monitor_from_rect, monitor_work_area};
use super::{hwnd_from_window_id, prectangle_from_rect, rect_from_prectangle};

/// A window handle with the platform's functions as its methods. Dropping it leaves the
/// system window alone, as in the original.
#[derive(Debug)]
pub struct Win32Window {
    wid: Cell<WindowId>,
}

impl Default for Win32Window {
    fn default() -> Self {
        Self::new(ptr::null_mut())
    }
}

impl Win32Window {
    pub const fn new(wid: WindowId) -> Self {
        Self { wid: Cell::new(wid) }
    }

    /// `HwndFromWindow`.
    pub fn hwnd(&self) -> HWND {
        hwnd_from_window_id(self.wid.get())
    }
}

/// `RectFromMonitor`: the work area of a monitor, or of the primary monitor when there
/// is no answer for that one.
fn rect_from_monitor(monitor: HMONITOR) -> RECT {
    monitor_work_area(monitor).unwrap_or_else(|| {
        let mut rc = RECT::default();
        if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut rc).cast(), 0) } == 0 { RECT::default() } else { rc }
    })
}

/// Move a rectangle inside a work area, so that a popup fits wholly on one screen. The
/// left and top edges win when it is larger than the area.
pub(super) fn fit_to_work_area(mut rc: PRectangle, work: RECT) -> PRectangle {
    if work.left < work.right {
        let work = prectangle_from_rect(work);
        if rc.right > work.right {
            rc.move_by(work.right - rc.right, 0.0);
        }
        if rc.bottom > work.bottom {
            rc.move_by(0.0, work.bottom - rc.bottom);
        }
        if rc.left < work.left {
            rc.move_by(work.left - rc.left, 0.0);
        }
        if rc.top < work.top {
            rc.move_by(0.0, work.top - rc.top);
        }
    }
    rc
}

impl Window for Win32Window {
    fn get_id(&self) -> WindowId {
        self.wid.get()
    }

    fn assign(&self, wid: WindowId) {
        self.wid.set(wid);
    }

    /// The handle is forgotten when `DestroyWindow` returns, so the window's own
    /// messages still find it, as in the original.
    fn destroy(&self) {
        let wid = self.wid.get();
        if !wid.is_null() {
            unsafe { DestroyWindow(hwnd_from_window_id(wid)) };
        }
        self.wid.set(ptr::null_mut());
    }

    fn get_client_position(&self) -> PRectangle {
        let mut rc = RECT::default();
        if self.created() {
            unsafe { GetClientRect(self.hwnd(), &mut rc) };
        }
        prectangle_from_rect(rc)
    }

    fn set_position_relative(&self, mut rc: PRectangle, relative_to: &dyn Window) {
        let style = unsafe { GetWindowLongW(self.hwnd(), GWL_STYLE) } as u32;
        if style & WS_POPUP != 0 {
            let mut pt_other = POINT::default();
            unsafe { ClientToScreen(hwnd_from_window_id(relative_to.get_id()), &mut pt_other) };
            rc.move_by(f64::from(pt_other.x), f64::from(pt_other.y));
            // If there is no monitor, that's just the main screen anyways.
            let monitor = monitor_from_rect(&rect_from_prectangle(rc));
            rc = fit_to_work_area(rc, rect_from_monitor(monitor));
        }
        self.set_position(rc);
    }

    fn show(&self, show: bool) {
        unsafe { ShowWindow(self.hwnd(), if show { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }

    fn invalidate_all(&self) {
        unsafe { InvalidateRect(self.hwnd(), ptr::null(), 0) };
    }

    fn get_position(&self) -> PRectangle {
        let mut rc = RECT::default();
        unsafe { GetWindowRect(self.hwnd(), &mut rc) };
        prectangle_from_rect(rc)
    }

    fn set_position(&self, rc: PRectangle) {
        unsafe {
            SetWindowPos(
                self.hwnd(),
                ptr::null_mut(),
                trunc_i32(rc.left),
                trunc_i32(rc.top),
                trunc_i32(rc.width()),
                trunc_i32(rc.height()),
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    fn invalidate_rectangle(&self, rc: PRectangle) {
        let rcw = rect_from_prectangle(rc);
        unsafe { InvalidateRect(self.hwnd(), &rcw, 0) };
    }

    fn set_cursor(&self, curs: Cursor) {
        choose_cursor(curs);
    }

    /// The work area of the monitor that `pt` is on; both are in the window's
    /// coordinates.
    fn get_monitor_rect(&self, pt: Point) -> PRectangle {
        let position = self.get_position();
        let pt_desktop = POINT { x: trunc_i32(pt.x + position.left), y: trunc_i32(pt.y + position.top) };
        let work = rect_from_monitor(monitor_from_point(pt_desktop));
        if work.left < work.right {
            let mut rc = prectangle_from_rect(work);
            rc.move_by(-position.left, -position.top);
            rc
        } else {
            PRectangle::default()
        }
    }
}

/// `Menu`: a popup menu. The methods take `&self` because the system runs the window
/// procedure of the editor, which owns the menu, while the menu is shown.
#[derive(Debug)]
pub struct Menu {
    mid: Cell<HMENU>,
}

impl Default for Menu {
    fn default() -> Self {
        Self { mid: Cell::new(ptr::null_mut()) }
    }
}

impl Menu {
    /// `GetID`.
    pub fn get_id(&self) -> HMENU {
        self.mid.get()
    }

    /// `CreatePopUp`.
    pub fn create_pop_up(&self) {
        self.destroy();
        self.mid.set(unsafe { CreatePopupMenu() });
    }

    pub fn destroy(&self) {
        let mid = self.mid.replace(ptr::null_mut());
        if !mid.is_null() {
            unsafe { DestroyMenu(mid) };
        }
    }

    /// Show the menu at a point of the screen until the user is done with it, then
    /// destroy it. The choice arrives as a WM_COMMAND message to `w`.
    pub fn show(&self, pt: Point, w: &dyn Window) {
        unsafe {
            system::track_popup_menu(self.mid.get(), TPM_RIGHTBUTTON, trunc_i32(pt.x - 4.0), trunc_i32(pt.y), 0, hwnd_from_window_id(w.get_id()), ptr::null());
        }
        self.destroy();
    }
}

impl PopUpMenu for Menu {
    fn create_pop_up(&self) {
        self.create_pop_up();
    }
    fn destroy(&self) {
        self.destroy();
    }
    fn show(&self, pt: Point, w: &dyn Window) {
        self.show(pt, w);
    }
}

/// The original leaks a menu that is created and never shown.
impl Drop for Menu {
    fn drop(&mut self) {
        self.destroy();
    }
}
