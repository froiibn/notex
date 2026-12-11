use std::cell::RefCell;
use std::io;
use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const MAX_NAME_UNITS: usize = 128;

const FIELD: i32 = 1000;

pub enum Input<'a> {
    Text {
        initial: &'a str,
        numeric: bool,
    },
    Select {
        names: &'a [String],
        selected: usize,
    },
}

pub enum InputValue {
    Text(String),
    Selection(usize),
}

struct Prompt<'a> {
    input: Input<'a>,
    result: Option<InputValue>,
    max_text_units: usize,
}

pub fn prompt(
    owner: HWND,
    caption: &str,
    label: &str,
    input: Input<'_>,
) -> io::Result<Option<InputValue>> {
    prompt_with_limit(owner, caption, label, input, MAX_NAME_UNITS)
}

pub fn prompt_with_limit(
    owner: HWND,
    caption: &str,
    label: &str,
    input: Input<'_>,
    max_text_units: usize,
) -> io::Result<Option<InputValue>> {
    prompt_localized(owner, caption, label, input, max_text_units, false, "OK", "Cancel")
}

#[expect(clippy::too_many_arguments, reason = "Prompt fields and limits stay explicit at the Windows dialog entry point")]
pub fn prompt_localized(
    owner: HWND,
    caption: &str,
    label: &str,
    input: Input<'_>,
    max_text_units: usize,
    rtl: bool,
    accept: &str,
    cancel: &str,
) -> io::Result<Option<InputValue>> {
    let template = dialog_template(caption, label, &input, rtl, accept, cancel);
    let state = RefCell::new(Prompt {
        input,
        result: None,
        max_text_units,
    });
    let instance = unsafe { GetModuleHandleW(null()) };
    let code = unsafe {
        DialogBoxIndirectParamW(
            instance,
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const state) as isize,
        )
    };
    if code == -1 {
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
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        let state = unsafe { &*(lparam as *const RefCell<Prompt<'_>>) };
        let field = unsafe { GetDlgItem(window, FIELD) };
        crate::dark_mode::style_dialog(window);
        let state = state.borrow();
        match &state.input {
            Input::Text { initial, .. } => {
                let mut text = Vec::new();
                write_wide(&mut text, initial);
                unsafe {
                    SendMessageW(field, EM_SETLIMITTEXT, state.max_text_units, 0);
                    SetWindowTextW(field, text.as_ptr());
                    SendMessageW(field, EM_SETSEL, 0, -1);
                }
            }
            Input::Select { names, selected } => {
                for name in *names {
                    let mut text = Vec::new();
                    write_wide(&mut text, name);
                    unsafe { SendMessageW(field, CB_ADDSTRING, 0, text.as_ptr() as isize) };
                }
                unsafe { SendMessageW(field, CB_SETCURSEL, *selected, 0) };
            }
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && wparam as u16 == IDOK as u16 {
        let state =
            unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Prompt<'_>>;
        if let Some(state) = unsafe { state.as_ref() } {
            if let Ok(mut state) = state.try_borrow_mut() {
                let field = unsafe { GetDlgItem(window, FIELD) };
                state.result = match &state.input {
                    Input::Text { .. } => {
                        let mut text = vec![0; state.max_text_units + 1];
                        let len =
                            unsafe { GetWindowTextW(field, text.as_mut_ptr(), text.len() as i32) };
                        Some(InputValue::Text(String::from_utf16_lossy(
                            &text[..len.max(0) as usize],
                        )))
                    }
                    Input::Select { names, .. } => {
                        let index = unsafe { SendMessageW(field, CB_GETCURSEL, 0, 0) };
                        (index >= 0 && (index as usize) < names.len())
                            .then_some(InputValue::Selection(index as usize))
                    }
                };
            } else {
                return 1;
            }
        }
        unsafe { EndDialog(window, IDOK as isize) };
        return 1;
    }
    0
}

fn dialog_template(caption: &str, label: &str, input: &Input<'_>, rtl: bool, accept: &str, cancel: &str) -> Vec<u32> {
    use crate::dialog_layout::*;
    const FIELD_TOP: u16 = MARGIN + LABEL_HEIGHT + 2;
    const SIZE: [u16; 2] = [220, FIELD_TOP + FIELD_HEIGHT + SECTION + BUTTON_HEIGHT + MARGIN];
    let width = SIZE[0] - 2 * MARGIN;
    let mut dialog = Template::modal(caption, SIZE, rtl);
    dialog.control(NO_ID, STATIC, VISIBLE, [MARGIN, MARGIN, width, LABEL_HEIGHT], label);
    match input {
        Input::Text { numeric, .. } => dialog.control(
            FIELD as u16,
            EDIT,
            if *numeric { NUMBER_FIELD } else { TEXT_FIELD },
            [MARGIN, FIELD_TOP, width, FIELD_HEIGHT],
            "",
        ),
        // A combo box template height includes its drop-down list.
        Input::Select { .. } => dialog.control(FIELD as u16, COMBO_BOX, DROP_LIST, [MARGIN, FIELD_TOP, width, 84], ""),
    };
    dialog.commands(SIZE, &[(IDOK as u16, accept), (IDCANCEL as u16, cancel)]);
    dialog.finish()
}

fn write_wide(words: &mut Vec<u16>, text: &str) {
    words.extend(text.encode_utf16().chain([0]));
}
