use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use super::send;

pub(crate) const SCROLL_MESSAGE: u32 = WM_APP + 35;
const ROWS: *const u16 = w!("notex.CompareLeadingRows");
const TOP: *const u16 = w!("notex.CompareDisplayTop");
const WHEEL: *const u16 = w!("notex.CompareWheelRemainder");
const PAGE: *const u16 = w!("notex.CompareViewportRows");
const SUBCLASS: usize = 1;
const SCI_ZOOMIN: u32 = 2333;
const SCI_ZOOMOUT: u32 = 2334;
const SCI_SETZOOM: u32 = 2373;

fn rows(editor: HWND) -> Option<usize> {
    (unsafe { GetPropW(editor, ROWS) } as usize).checked_sub(1)
}

pub(super) fn install(editors: [HWND; 2], leading: [usize; 2]) {
    if leading == [0, 0] {
        return;
    }
    for (editor, rows) in editors.into_iter().zip(leading) {
        unsafe {
            SetPropW(editor, ROWS, (rows + 1) as _);
            SetPropW(editor, TOP, 0 as _);
            SetWindowSubclass(editor, Some(procedure), SUBCLASS, 0);
        }
    }
}

pub(super) fn set_top(editors: [HWND; 2], top: usize) {
    for editor in editors {
        if rows(editor).is_some() {
            unsafe { SetPropW(editor, TOP, top as _) };
        }
    }
}

pub(crate) fn padding(editor: HWND) -> usize {
    rows(editor).map_or(0, |rows| {
        rows.saturating_sub(unsafe { GetPropW(editor, TOP) } as usize)
    })
}

pub(crate) fn set_viewport(editor: HWND, page: usize) {
    if rows(editor).is_some() {
        unsafe { SetPropW(editor, PAGE, page.max(1) as _) };
    }
}

pub(super) fn reflow(editor: HWND) {
    unsafe { PostMessageW(GetParent(editor), SCROLL_MESSAGE, 0, 0) };
}

pub(crate) fn scroll_range(
    editor: HWND,
    position: isize,
    last: isize,
    page: isize,
) -> (isize, isize, isize) {
    let Some(rows) = rows(editor) else {
        return (position, last, page);
    };
    let padding = padding(editor) as isize;
    let full_page = (unsafe { GetPropW(editor, PAGE) } as isize).max(page);
    let end_at_last = send(editor, 2278, 0, 0) != 0;
    (
        position + rows as isize - padding,
        last + rows as isize + if end_at_last { page - full_page } else { 0 },
        full_page,
    )
}

pub(crate) fn request_scroll(editor: HWND, desired: isize) -> bool {
    if rows(editor).is_none() {
        return false;
    }
    let lines = send(editor, 2154, 0, 0).max(1) as usize;
    let displayed = send(editor, 2220, lines, 0).max(1);
    let page = send(editor, 2370, 0, 0).max(1);
    let last = displayed
        - if send(editor, 2278, 0, 0) != 0 {
            page
        } else {
            1
        };
    let (_, last, _) = scroll_range(editor, 0, last, page);
    unsafe {
        PostMessageW(
            GetParent(editor),
            SCROLL_MESSAGE,
            editor as usize,
            desired.clamp(0, last.max(0)),
        );
    }
    true
}

pub(super) fn clear(editor: HWND) {
    if rows(editor).is_some() {
        unsafe {
            RemoveWindowSubclass(editor, Some(procedure), SUBCLASS);
            RemovePropW(editor, ROWS);
            RemovePropW(editor, TOP);
            RemovePropW(editor, WHEEL);
            RemovePropW(editor, PAGE);
        }
        reflow(editor);
    }
}

unsafe extern "system" fn procedure(
    editor: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        clear(editor);
    } else if message == WM_MOUSEWHEEL && wparam & (4 | 8) == 0 {
        let delta =
            ((wparam >> 16) as u16 as i16) as isize + unsafe { GetPropW(editor, WHEEL) } as isize;
        let steps = delta / WHEEL_DELTA as isize;
        unsafe { SetPropW(editor, WHEEL, (delta % WHEEL_DELTA as isize) as _) };
        if steps != 0 {
            let mut lines = 3u32;
            unsafe {
                SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0)
            };
            let lines = if lines == u32::MAX {
                send(editor, 2370, 0, 0).max(1)
            } else {
                lines as isize
            };
            let top = unsafe { GetPropW(editor, TOP) } as isize;
            request_scroll(editor, top - steps * lines);
        }
        return 0;
    }
    let result = unsafe { DefSubclassProc(editor, message, wparam, lparam) };
    if matches!(message, SCI_ZOOMIN | SCI_ZOOMOUT | SCI_SETZOOM)
        || (message == WM_MOUSEWHEEL && wparam & 8 != 0)
    {
        reflow(editor);
    }
    result
}
