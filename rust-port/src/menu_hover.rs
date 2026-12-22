//! Moves an open title bar menu with the pointer, the way a native menu bar does.
//!
//! Each heading is a button that tracks its own popup. The menu loop of Windows keeps the
//! mouse until the popup closes, so a filter of that loop watches for the pointer on
//! another heading, closes the popup and names the menu to open instead.

use std::{cell::Cell, ptr::null_mut};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::*,
};

use crate::workbench;

#[derive(Clone, Copy)]
struct Open {
    owner: HWND,
    command: u16,
    /// Where the pointer was. A menu opened from the keyboard or by an accessibility tool
    /// stays while a resting pointer happens to be on another heading.
    pointer: POINT,
}

thread_local! {
    static OPEN: Cell<Option<Open>> = const { Cell::new(None) };
    static NEXT: Cell<Option<u16>> = const { Cell::new(None) };
}

/// Runs `track`, which shows the popup of heading `command`. Returns the command of the
/// heading the pointer went to, when that is what closed the popup.
pub fn track(owner: HWND, command: u16, track: impl FnOnce()) -> Option<u16> {
    let mut pointer = POINT::default();
    unsafe { GetCursorPos(&mut pointer) };
    OPEN.set(Some(Open { owner, command, pointer }));
    NEXT.set(None);
    // Without the hook the menus still open with a click.
    let hook = unsafe { SetWindowsHookExW(WH_MSGFILTER, Some(filter), null_mut(), GetCurrentThreadId()) };
    track();
    if !hook.is_null() {
        unsafe { UnhookWindowsHookEx(hook) };
    }
    OPEN.set(None);
    NEXT.take()
}

fn other_heading(open: Open, point: POINT) -> Option<u16> {
    if point.x == open.pointer.x && point.y == open.pointer.y {
        return None;
    }
    // The popup can cover the headings; then the pointer is on the popup.
    let window = unsafe { WindowFromPoint(point) };
    if window.is_null() || unsafe { GetParent(window) } != open.owner {
        return None;
    }
    let command = u16::try_from(unsafe { GetDlgCtrlID(window) }).ok()?;
    (command != open.command && workbench::is_title_menu(command)).then_some(command)
}

unsafe extern "system" fn filter(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32
        && lparam != 0
        && NEXT.get().is_none()
        && let Some(open) = OPEN.get()
    {
        let message = unsafe { &*(lparam as *const MSG) };
        if message.message == WM_MOUSEMOVE
            && let Some(command) = other_heading(open, message.pt)
        {
            NEXT.set(Some(command));
            unsafe { EndMenu() };
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}
