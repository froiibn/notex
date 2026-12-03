use std::{cell::RefCell, io, ptr::null};

use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{BST_CHECKED, BST_UNCHECKED},
        WindowsAndMessaging::*,
    },
};

use crate::{editor::Editor, legacy_settings::LanguageMenu};

pub const COMMAND: u16 = 9145;

const ENABLED: i32 = 6501;
const DISABLED: i32 = 6502;
const DISABLE: u16 = 6503;
const ENABLE: u16 = 6504;
const COMPACT: i32 = 6507;

struct Dialog {
    menu: LanguageMenu,
    languages: Vec<(&'static str, &'static str)>,
    error: Option<io::Error>,
}

pub fn show(owner: HWND, menu: LanguageMenu) -> io::Result<Option<LanguageMenu>> {
    let mut languages: Vec<_> = Editor::supported_languages()
        .filter(|&(id, _)| LanguageMenu::is_managed(id))
        .collect();
    languages.sort_by_cached_key(|&(_, label)| label.to_ascii_lowercase());
    let dialog = RefCell::new(Dialog {
        menu,
        languages,
        error: None,
    });
    let template = dialog_template();
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const dialog) as isize,
        )
    };
    let dialog = dialog.into_inner();
    if let Some(error) = dialog.error {
        return Err(error);
    }
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok((result == IDOK as isize).then_some(dialog.menu))
}

impl Dialog {
    fn populate(&self, dialog: HWND) -> io::Result<()> {
        for id in [ENABLED, DISABLED] {
            send(dialog, id, LB_RESETCONTENT, 0, 0);
        }
        for (index, &(id, label)) in self.languages.iter().enumerate() {
            let list = if self.menu.includes(id) {
                ENABLED
            } else {
                DISABLED
            };
            let label: Vec<_> = label.encode_utf16().chain([0]).collect();
            let row = send(dialog, list, LB_ADDSTRING, 0, label.as_ptr() as isize);
            if row < 0 || send(dialog, list, LB_SETITEMDATA, row as usize, index as isize) < 0 {
                return Err(io::Error::other("Could not populate the language list"));
            }
        }
        Ok(())
    }

    fn move_selected(&mut self, dialog: HWND, enable: bool) -> io::Result<()> {
        let source = if enable { DISABLED } else { ENABLED };
        let count = send(dialog, source, LB_GETCOUNT, 0, 0);
        let mut moved = false;
        for row in 0..count.max(0) as usize {
            if send(dialog, source, LB_GETSEL, row, 0) <= 0 {
                continue;
            }
            let index = send(dialog, source, LB_GETITEMDATA, row, 0);
            if let Some(&(id, _)) = self.languages.get(index as usize) {
                self.menu.set_included(id, enable);
                moved = true;
            }
        }
        if moved {
            self.populate(dialog)?;
        }
        Ok(())
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
    }
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Dialog>;
    let Some(state) = (unsafe { pointer.as_ref() }) else {
        return 0;
    };
    let Ok(mut state) = state.try_borrow_mut() else {
        return 0;
    };
    let result = match (message, wparam as u16) {
        (WM_INITDIALOG, _) => {
            let checked = if state.menu.compact {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            };
            send(window, COMPACT, BM_SETCHECK, checked as usize, 0);
            state.populate(window)
        }
        (WM_COMMAND, DISABLE) => state.move_selected(window, false),
        (WM_COMMAND, ENABLE) => state.move_selected(window, true),
        (WM_COMMAND, command) if command == IDOK as u16 => {
            state.menu.compact = send(window, COMPACT, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            unsafe { EndDialog(window, IDOK as isize) };
            return 1;
        }
        (WM_CLOSE, _) => {
            unsafe { EndDialog(window, IDCANCEL as isize) };
            return 1;
        }
        (WM_COMMAND, command) if command == IDCANCEL as u16 => {
            unsafe { EndDialog(window, IDCANCEL as isize) };
            return 1;
        }
        _ => return 0,
    };
    if let Err(error) = result {
        state.error = Some(error);
        unsafe { EndDialog(window, IDCANCEL as isize) };
    }
    1
}

fn send(dialog: HWND, id: i32, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(GetDlgItem(dialog, id), message, wparam, lparam) }
}

fn dialog_template() -> Vec<u32> {
    let style =
        WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME | DS_SETFONT) as u32;
    let visible = WS_CHILD | WS_VISIBLE;
    let tab = visible | WS_TABSTOP;
    let list = tab | WS_BORDER | WS_VSCROLL | (LBS_NOTIFY | LBS_EXTENDEDSEL) as u32;
    let check = tab | BS_AUTOCHECKBOX as u32;
    let controls = [
        (6505, [8, 8, 131, 10], visible, 0x82, "Visible languages"),
        (6506, [209, 8, 131, 10], visible, 0x82, "Hidden languages"),
        (ENABLED as u16, [8, 21, 131, 151], list, 0x83, ""),
        (DISABLED as u16, [209, 21, 131, 151], list, 0x83, ""),
        (DISABLE, [146, 67, 55, 15], tab, 0x80, "&Hide"),
        (ENABLE, [146, 91, 55, 15], tab, 0x80, "&Show"),
        (
            COMPACT as u16,
            [8, 181, 290, 12],
            check,
            0x80,
            "Group languages by letter on next launch",
        ),
        (
            IDOK as u16,
            [230, 200, 51, 15],
            tab | BS_DEFPUSHBUTTON as u32,
            0x80,
            "OK",
        ),
        (IDCANCEL as u16, [289, 200, 51, 15], tab, 0x80, "Cancel"),
    ];
    let mut words = vec![style as u16, (style >> 16) as u16, 0, 0];
    words.extend([controls.len() as u16, 0, 0, 348, 223, 0, 0]);
    words.extend("Language Menu".encode_utf16().chain([0]));
    words.push(9);
    words.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, rect, style, class, title) in controls {
        if !words.len().is_multiple_of(2) {
            words.push(0);
        }
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(rect);
        words.extend([id, u16::MAX, class]);
        words.extend(title.encode_utf16().chain([0]));
        words.push(0);
    }
    words
        .chunks(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16))
        .collect()
}
