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
    use crate::dialog_layout::*;
    const SIZE: [u16; 2] = [245, 134];
    let width = SIZE[0] - 2 * MARGIN;
    let buttons = command_row(SIZE, &[BUTTON_WIDTH, BUTTON_WIDTH]);
    super::build_dialog_template(
        "Large Files",
        SIZE,
        &[
            (ENABLED, [MARGIN, MARGIN, width, CHECK_HEIGHT], CHECK, BUTTON, "&Restrict features when opening large files"),
            (-1, [MARGIN, 26 + LABEL_DROP, 102, LABEL_HEIGHT], VISIBLE, STATIC, "&Threshold (MiB)"),
            (THRESHOLD, [112, 26, 45, FIELD_HEIGHT], NUMBER_FIELD, EDIT, ""),
            (NO_WRAP, [MARGIN, 48, width, CHECK_HEIGHT], CHECK, BUTTON, "Turn off &word wrap globally when opening"),
            (ALLOW_COMPLETION, [MARGIN, 62, width, CHECK_HEIGHT], CHECK, BUTTON, "Allow auto-&completion"),
            (ALLOW_LINKS, [MARGIN, 76, width, CHECK_HEIGHT], CHECK, BUTTON, "Allow clickable &links"),
            (-1, [MARGIN, 94, width, LABEL_HEIGHT], VISIBLE, STATIC, "Reopen documents to apply the file size threshold."),
            (IDOK, buttons[0], DEFAULT_PUSH, BUTTON, "OK"),
            (IDCANCEL, buttons[1], PUSH, BUTTON, "Cancel"),
        ],
        false,
    )
}
