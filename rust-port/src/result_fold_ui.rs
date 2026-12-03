use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use super::{listbox, send};

pub(super) const SUMMARY: u16 = 624;
const FOLDED: *const u16 = w!("notex.Finder.Folded");

pub(super) fn folded(panel: HWND) -> bool {
    unsafe { !GetPropW(panel, FOLDED).is_null() }
}

pub(super) fn summary(panel: HWND) -> HWND {
    unsafe { GetDlgItem(panel, i32::from(SUMMARY)) }
}

pub(super) fn initialize(panel: HWND) {
    unsafe { ShowWindow(summary(panel), SW_HIDE) };
}

pub(super) fn cleanup(panel: HWND) {
    unsafe { RemovePropW(panel, FOLDED) };
}

pub(super) fn set(panel: HWND, list: HWND, fold: bool) {
    if folded(panel) == fold {
        return;
    }
    unsafe {
        if fold {
            if SetPropW(panel, FOLDED, panel) == 0 {
                return;
            }
        } else {
            RemovePropW(panel, FOLDED);
        }
        let summary = summary(panel);
        let open = GetDlgItem(panel, IDOK);
        let focus = GetFocus();
        if fold {
            send(panel, DM_SETDEFID, usize::from(SUMMARY), 0);
            ShowWindow(summary, SW_SHOWNA);
            ShowWindow(open, SW_HIDE);
            ShowWindow(list, SW_HIDE);
            if focus == list || focus == open {
                SetFocus(summary);
            }
        } else {
            send(panel, DM_SETDEFID, IDOK as usize, 0);
            ShowWindow(list, SW_SHOWNA);
            ShowWindow(open, SW_SHOWNA);
            ShowWindow(summary, SW_HIDE);
            if focus == summary {
                SetFocus(list);
            }
        }
    }
}

pub(super) fn append_actions(menu: HMENU, panel: HWND, list: HWND) {
    let fold = folded(panel);
    let have_rows = send(list, LB_GETCOUNT, 0, 0) > 0;
    let have_file_groups = have_rows && listbox::file_group(list, 0).is_some();
    let state = |enabled| MF_STRING | if enabled { MF_ENABLED } else { MF_GRAYED };
    unsafe {
        AppendMenuW(
            menu,
            state(!fold && have_rows),
            usize::from(listbox::FOLD_ALL),
            w!("Fold All"),
        );
        AppendMenuW(
            menu,
            state(fold || have_file_groups),
            usize::from(listbox::UNFOLD_ALL),
            w!("Unfold All"),
        );
    }
}
