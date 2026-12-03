use std::cell::RefCell;
use std::io;
use std::ptr::null;

use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{BST_CHECKED, EM_SETLIMITTEXT},
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::w;

use crate::editor_settings::LargeFiles;

const ENABLED: i32 = 1001;
const THRESHOLD: i32 = 1002;
const NO_WRAP: i32 = 1003;
const ALLOW_COMPLETION: i32 = 1004;
const ALLOW_LINKS: i32 = 1005;

struct Dialog {
    initial: LargeFiles,
    result: Option<LargeFiles>,
}

pub(super) fn show(owner: HWND, initial: LargeFiles) -> io::Result<Option<LargeFiles>> {
    let template = template();
    let state = RefCell::new(Dialog {
        initial,
        result: None,
    });
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const state) as isize,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(state.into_inner().result)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || (message == WM_COMMAND && id == IDCANCEL) {
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
        let state = unsafe { &*(lparam as *const RefCell<Dialog>) };
        let initial = state.borrow().initial;
        for (id, checked) in [
            (ENABLED, initial.enabled),
            (NO_WRAP, initial.deactivate_word_wrap),
            (ALLOW_COMPLETION, initial.allow_auto_completion),
            (ALLOW_LINKS, initial.allow_clickable_links),
        ] {
            let checked = if checked { BST_CHECKED as usize } else { 0 };
            super::send(window, id, BM_SETCHECK, checked, 0);
        }
        super::send(window, THRESHOLD, EM_SETLIMITTEXT, 4, 0);
        super::set_text(
            window,
            THRESHOLD,
            &super::wide(&initial.threshold_mib.to_string()),
        );
        return 1;
    }
    if message != WM_COMMAND || id != IDOK {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Dialog>;
    let Some(state) = (unsafe { pointer.as_ref() }) else {
        return 0;
    };
    let threshold = super::number(
        window,
        THRESHOLD,
        u32::from(LargeFiles::MAX_THRESHOLD_MIB),
        "Threshold",
    );
    match threshold {
        Ok(threshold_mib) => {
            state.borrow_mut().result = Some(LargeFiles {
                enabled: super::checked(window, ENABLED),
                threshold_mib: threshold_mib as u16,
                deactivate_word_wrap: super::checked(window, NO_WRAP),
                allow_auto_completion: super::checked(window, ALLOW_COMPLETION),
                allow_clickable_links: super::checked(window, ALLOW_LINKS),
            });
            unsafe { EndDialog(window, IDOK as isize) };
        }
        Err(error) => {
            let text = super::wide(&error.to_string());
            unsafe {
                crate::confirmation::message_box(
                    window,
                    text.as_ptr(),
                    w!("Large Files"),
                    MB_OK | MB_ICONERROR,
                )
            };
        }
    }
    1
}

fn template() -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const EDIT: u16 = 0x81;
    const STATIC: u16 = 0x82;
    const VISIBLE: u32 = WS_CHILD | WS_VISIBLE;
    const TAB: u32 = VISIBLE | WS_TABSTOP;
    const CHECK: u32 = TAB | BS_AUTOCHECKBOX as u32;
    const NUMBER: u32 = TAB | WS_BORDER | ES_AUTOHSCROLL as u32 | ES_NUMBER as u32;
    super::build_dialog_template(
        "Large Files",
        [245, 129],
        &[
            (
                ENABLED,
                [10, 9, 225, 12],
                CHECK,
                BUTTON,
                "&Restrict features when opening large files",
            ),
            (-1, [10, 29, 102, 11], VISIBLE, STATIC, "&Threshold (MiB)"),
            (THRESHOLD, [113, 26, 45, 14], NUMBER, EDIT, ""),
            (
                NO_WRAP,
                [10, 47, 225, 12],
                CHECK,
                BUTTON,
                "Turn off &word wrap globally when opening",
            ),
            (
                ALLOW_COMPLETION,
                [10, 63, 225, 12],
                CHECK,
                BUTTON,
                "Allow auto-&completion",
            ),
            (
                ALLOW_LINKS,
                [10, 79, 225, 12],
                CHECK,
                BUTTON,
                "Allow clickable &links",
            ),
            (
                -1,
                [10, 98, 225, 11],
                VISIBLE,
                STATIC,
                "Reopen documents to apply the file size threshold.",
            ),
            (
                IDOK,
                [128, 111, 50, 14],
                TAB | BS_DEFPUSHBUTTON as u32,
                BUTTON,
                "OK",
            ),
            (IDCANCEL, [184, 111, 50, 14], TAB, BUTTON, "Cancel"),
        ],
        false,
    )
}
