//! The password prompts of protected files: one field to open a file, two to choose a
//! password. Both stay open with a message until the input is usable.
use std::cell::RefCell;
use std::io;
use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::dialog_layout::*;

const FIRST: i32 = 1000;
const SECOND: i32 = 1001;
const MESSAGE: i32 = 1002;
const MAX_UNITS: usize = 256;
const END_ELLIPSIS: u32 = 0x4000;
const PASSWORD: u32 = TEXT_FIELD | ES_PASSWORD as u32;

/// A password that is wiped when it is dropped.
pub(crate) struct Password(String);

impl Password {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Drop for Password {
    fn drop(&mut self) {
        for byte in unsafe { self.0.as_mut_vec() } {
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
    }
}

struct State {
    confirm: bool,
    message: String,
    result: Option<Password>,
}

/// Asks for the password of `name`. `message` explains why it is asked again.
pub(crate) fn ask(owner: HWND, name: &str, message: Option<&str>) -> io::Result<Option<Password>> {
    run(owner, name, false, message.unwrap_or_default())
}

/// Asks for a new password for `name`, twice.
pub(crate) fn choose(owner: HWND, name: &str) -> io::Result<Option<Password>> {
    run(owner, name, true, "")
}

fn run(owner: HWND, name: &str, confirm: bool, message: &str) -> io::Result<Option<Password>> {
    let template = template(name, confirm);
    let state = RefCell::new(State { confirm, message: message.to_owned(), result: None });
    let code = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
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

fn template(name: &str, confirm: bool) -> Vec<u32> {
    const WIDTH: u16 = 220;
    let inner = WIDTH - 2 * MARGIN;
    let mut top = MARGIN;
    let mut rows = Vec::new();
    let caption = if confirm { "Set Password" } else { "Password" };
    let first = if confirm {
        format!("New password for {name}:")
    } else {
        format!("Enter the password for {name}:")
    };
    rows.push((NO_ID, STATIC, VISIBLE | END_ELLIPSIS, [MARGIN, top, inner, LABEL_HEIGHT], first));
    top += LABEL_HEIGHT + LABEL_DROP;
    rows.push((FIRST as u16, EDIT, PASSWORD, [MARGIN, top, inner, FIELD_HEIGHT], String::new()));
    top += FIELD_HEIGHT + GAP;
    if confirm {
        rows.push((NO_ID, STATIC, VISIBLE, [MARGIN, top, inner, LABEL_HEIGHT], "Confirm the password:".to_owned()));
        top += LABEL_HEIGHT + LABEL_DROP;
        rows.push((SECOND as u16, EDIT, PASSWORD, [MARGIN, top, inner, FIELD_HEIGHT], String::new()));
        top += FIELD_HEIGHT + GAP;
        rows.push((
            NO_ID,
            STATIC,
            VISIBLE,
            [MARGIN, top, inner, LABEL_HEIGHT * 2],
            "NoteX cannot open the file without this password. A forgotten password cannot be recovered.".to_owned(),
        ));
        top += LABEL_HEIGHT * 2 + GAP;
    }
    rows.push((MESSAGE as u16, STATIC, VISIBLE, [MARGIN, top, inner, LABEL_HEIGHT], String::new()));
    top += LABEL_HEIGHT;
    let size = [WIDTH, top + SECTION + BUTTON_HEIGHT + MARGIN];
    let mut dialog = Template::modal(caption, size, false);
    for (id, class, style, bounds, text) in &rows {
        dialog.control(*id, *class, *style, *bounds, text);
    }
    dialog.commands(size, &[(IDOK as u16, "OK"), (IDCANCEL as u16, "Cancel")]);
    dialog.finish()
}

fn field_text(window: HWND, id: i32) -> Password {
    let field = unsafe { GetDlgItem(window, id) };
    let mut units = vec![0u16; MAX_UNITS + 1];
    let length = unsafe { GetWindowTextW(field, units.as_mut_ptr(), units.len() as i32) }.max(0);
    let password = Password(String::from_utf16_lossy(&units[..length as usize]));
    for unit in &mut units {
        unsafe { std::ptr::write_volatile(unit, 0) };
    }
    password
}

fn show_message(window: HWND, text: &str) {
    let text: Vec<u16> = crate::ui_text::tr(text).encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(window, MESSAGE, text.as_ptr()) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam) };
        crate::dark_mode::style_dialog(window);
        let state = unsafe { &*(lparam as *const RefCell<State>) };
        for id in [FIRST, SECOND] {
            unsafe { SendMessageW(GetDlgItem(window, id), EM_SETLIMITTEXT, MAX_UNITS, 0) };
        }
        show_message(window, &state.borrow().message);
        unsafe { SetFocus(GetDlgItem(window, FIRST)) };
        // Focus was set here.
        return 0;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && wparam as u16 == IDOK as u16 {
        let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<State>;
        let Some(state) = (unsafe { state.as_ref() }) else { return 1 };
        let Ok(mut state) = state.try_borrow_mut() else { return 1 };
        let password = field_text(window, FIRST);
        if password.as_str().is_empty() {
            show_message(window, "Enter a password.");
            unsafe { SetFocus(GetDlgItem(window, FIRST)) };
            return 1;
        }
        if state.confirm && field_text(window, SECOND).as_str() != password.as_str() {
            show_message(window, "The two passwords are not the same.");
            unsafe {
                SetDlgItemTextW(window, SECOND, [0u16].as_ptr());
                SetFocus(GetDlgItem(window, SECOND));
            }
            return 1;
        }
        state.result = Some(password);
        unsafe { EndDialog(window, IDOK as isize) };
        return 1;
    }
    0
}
