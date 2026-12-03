use std::{io, ops::Range, ptr::null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, CheckRadioButton, EM_SETLIMITTEXT, IsDlgButtonChecked,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub const FIND_CHAR_IN_RANGE: u16 = 43052;

const NON_ASCII: i32 = 2901;
const ASCII: i32 = 2902;
const CUSTOM: i32 = 2903;
const RANGE_START: i32 = 2904;
const RANGE_END: i32 = 2905;
const UP: i32 = 2906;
const DOWN: i32 = 2907;
const WRAP: i32 = 2909;
const FIND_BUTTON: i32 = 2910;
const FIND: u16 = FIND_BUTTON as u16;
const FEEDBACK: i32 = 2911;
const UNICODE: i32 = 2912;
const MAX_CODE_POINT: u32 = 0x10_ffff;

const SCI_GETLENGTH: u32 = 2006;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GOTOPOS: u32 = 2025;
const SCI_SETSEL: u32 = 2160;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_ENSUREVISIBLE: u32 = 2232;
const SCI_GETRANGEPOINTER: u32 = 2643;

#[derive(Default)]
pub struct FindChar {
    dialog: HWND,
}

impl FindChar {
    pub fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.dialog) } != 0 {
            self.dialog
        } else {
            null_mut()
        }
    }

    pub fn command(&mut self, id: u16, owner: HWND, editor: HWND) -> io::Result<bool> {
        match id {
            FIND_CHAR_IN_RANGE => {
                if self.dialog.is_null() {
                    self.dialog = create_dialog(owner)?;
                }
                unsafe {
                    SetDlgItemTextW(self.dialog, FEEDBACK, w!(""));
                    ShowWindow(self.dialog, SW_SHOW);
                    SetForegroundWindow(self.dialog);
                    SetFocus(GetDlgItem(self.dialog, FIND_BUTTON));
                }
            }
            FIND if !self.dialog().is_null() => {
                let unicode = checked(self.dialog, UNICODE);
                let maximum = if unicode { MAX_CODE_POINT } else { 255 };
                let Some((low, high)) = selected_range(self.dialog, maximum) else {
                    let message = if unicode {
                        w!("Enter an ordered range between 0 and 1114111.")
                    } else {
                        w!("Enter an ordered byte range between 0 and 255.")
                    };
                    unsafe { SetDlgItemTextW(self.dialog, FEEDBACK, message) };
                    return Ok(true);
                };
                let found = select_character(
                    editor,
                    low..=high,
                    checked(self.dialog, UP),
                    checked(self.dialog, WRAP),
                    unicode,
                )?;
                let feedback = if found { w!("") } else { w!("No match found.") };
                unsafe { SetDlgItemTextW(self.dialog, FEEDBACK, feedback) };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn selected_range(dialog: HWND, maximum: u32) -> Option<(u32, u32)> {
    if checked(dialog, NON_ASCII) {
        Some((128, maximum))
    } else if checked(dialog, ASCII) {
        Some((0, 127))
    } else {
        let low = range_value(dialog, RANGE_START)?;
        let high = range_value(dialog, RANGE_END)?;
        (low <= high && high <= maximum).then_some((low, high))
    }
}

fn range_value(dialog: HWND, id: i32) -> Option<u32> {
    let mut text = [0; 10];
    let written =
        unsafe { GetDlgItemTextW(dialog, id, text.as_mut_ptr(), text.len() as i32) } as usize;
    if written > 8 {
        return None;
    }
    let text = String::from_utf16(&text[..written]).ok()?;
    parse_code_point(&text)
}

fn parse_code_point(text: &str) -> Option<u32> {
    let text = text.trim();
    let value = match text.strip_prefix("U+").or_else(|| text.strip_prefix("u+")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => text.parse().ok()?,
    };
    (value <= MAX_CODE_POINT).then_some(value)
}

fn checked(dialog: HWND, id: i32) -> bool {
    unsafe { IsDlgButtonChecked(dialog, id) == BST_CHECKED }
}

fn select_character(
    editor: HWND,
    codes: std::ops::RangeInclusive<u32>,
    backward: bool,
    wrap: bool,
    unicode: bool,
) -> io::Result<bool> {
    let length = send(editor, SCI_GETLENGTH, 0, 0).max(0) as usize;
    if length == 0 {
        return Ok(false);
    }
    let caret = (send(editor, SCI_GETCURRENTPOS, 0, 0).max(0) as usize).min(length);
    let pointer = send(editor, SCI_GETRANGEPOINTER, 0, length as isize) as *const u8;
    if pointer.is_null() {
        return Err(io::Error::other("Could not read the document."));
    }
    let found = {
        // Scintilla keeps this range contiguous until the next document
        // operation. The scan sends no messages while the bytes are borrowed.
        let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
        if unicode {
            find_character(bytes, caret, codes, backward, wrap)
        } else {
            find_byte(bytes, caret, codes, backward, wrap).map(|position| position..position + 1)
        }
    };
    let Some(range) = found else {
        return Ok(false);
    };
    let line = send(editor, SCI_LINEFROMPOSITION, range.start, 0);
    send(editor, SCI_ENSUREVISIBLE, line as usize, 0);
    send(editor, SCI_GOTOPOS, range.start, 0);
    let (anchor, caret) = if backward {
        (range.end, range.start)
    } else {
        (range.start, range.end)
    };
    send(editor, SCI_SETSEL, anchor, caret as isize);
    send(editor, SCI_SCROLLCARET, 0, 0);
    Ok(true)
}

fn find_byte(
    bytes: &[u8],
    caret: usize,
    codes: std::ops::RangeInclusive<u32>,
    backward: bool,
    wrap: bool,
) -> Option<usize> {
    let matches = |&byte: &u8| codes.contains(&u32::from(byte));
    if backward {
        let local = bytes[..caret].iter().rposition(matches);
        if local.is_some() || !wrap {
            local
        } else {
            bytes[caret..]
                .iter()
                .rposition(matches)
                .map(|position| caret + position)
        }
    } else {
        bytes[caret..]
            .iter()
            .position(matches)
            .map(|position| caret + position)
            .or_else(|| {
                if wrap {
                    bytes[..caret].iter().position(matches)
                } else {
                    None
                }
            })
    }
}

fn find_character(
    bytes: &[u8],
    caret: usize,
    codes: std::ops::RangeInclusive<u32>,
    backward: bool,
    wrap: bool,
) -> Option<Range<usize>> {
    let matches = |value: char| codes.contains(&(value as u32));
    let local = if backward {
        scan_backward(&bytes[..caret], &matches)
    } else {
        scan_forward(&bytes[caret..], &matches).map(|range| range.start + caret..range.end + caret)
    };
    local.or_else(|| {
        if !wrap {
            None
        } else if backward {
            scan_backward(bytes, &matches)
        } else {
            scan_forward(bytes, &matches)
        }
    })
}

fn scan_forward(bytes: &[u8], matches: &impl Fn(char) -> bool) -> Option<Range<usize>> {
    let mut start = 0;
    while start < bytes.len() {
        if let Some((character, width)) = decode_character(&bytes[start..]) {
            if matches(character) {
                return Some(start..start + width);
            }
            start += width;
        } else {
            start += 1;
        }
    }
    None
}

fn scan_backward(bytes: &[u8], matches: &impl Fn(char) -> bool) -> Option<Range<usize>> {
    let mut end = bytes.len();
    while end > 0 {
        let mut start = end - 1;
        while start > 0 && end - start < 4 && bytes[start] & 0b1100_0000 == 0b1000_0000 {
            start -= 1;
        }
        if let Some((character, width)) = decode_character(&bytes[start..end])
            && start + width == end
        {
            if matches(character) {
                return Some(start..end);
            }
            end = start;
        } else {
            end -= 1;
        }
    }
    None
}

fn decode_character(bytes: &[u8]) -> Option<(char, usize)> {
    let width = match *bytes.first()? {
        value @ 0..=0x7f => return Some((char::from(value), 1)),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let character = std::str::from_utf8(bytes.get(..width)?)
        .ok()?
        .chars()
        .next()?;
    Some((character, width))
}

fn send(editor: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(editor, message, wparam, lparam) }
}

#[repr(C, align(4))]
struct DialogTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_dialog(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = DialogTemplate {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_CENTER as u32,
            cx: 260,
            cy: 102,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let dialog = unsafe {
        CreateDialogIndirectParamW(instance, &template.header, owner, Some(dialog_proc), 0)
    };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    if let Err(error) = create_controls(dialog, instance) {
        unsafe { DestroyWindow(dialog) };
        return Err(error);
    }
    unsafe {
        SetWindowTextW(dialog, w!("Find Characters in Range"));
        CheckRadioButton(dialog, NON_ASCII, CUSTOM, NON_ASCII);
        CheckRadioButton(dialog, UP, DOWN, DOWN);
        SetDlgItemInt(dialog, RANGE_START, 0, 0);
        SetDlgItemInt(dialog, RANGE_END, 255, 0);
        SendMessageW(dialog, DM_SETDEFID, usize::from(FIND), 0);
        for id in [RANGE_START, RANGE_END] {
            SendMessageW(GetDlgItem(dialog, id), EM_SETLIMITTEXT, 8, 0);
        }
    }
    update_range_controls(dialog);
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

fn create_controls(dialog: HWND, instance: HINSTANCE) -> io::Result<()> {
    let label = w!("STATIC");
    let edit = w!("EDIT");
    let button = w!("BUTTON");
    let input = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let radio = WS_TABSTOP | BS_AUTORADIOBUTTON as u32;
    let push = WS_TABSTOP | BS_PUSHBUTTON as u32;
    let controls = [
        (
            NON_ASCII,
            button,
            w!("&Non-ASCII (128–255)"),
            radio | WS_GROUP,
            [7, 7, 170, 12],
        ),
        (ASCII, button, w!("&ASCII (0–127)"), radio, [7, 22, 170, 12]),
        (CUSTOM, button, w!("Custom &range:"), radio, [7, 37, 65, 12]),
        (RANGE_START, edit, w!(""), input, [73, 35, 42, 14]),
        (0, label, w!("to"), 0, [119, 38, 10, 10]),
        (RANGE_END, edit, w!(""), input, [132, 35, 42, 14]),
        (
            UNICODE,
            button,
            w!("&Unicode code points"),
            WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            [7, 51, 123, 12],
        ),
        (UP, button, w!("&Up"), radio | WS_GROUP, [7, 67, 43, 12]),
        (DOWN, button, w!("&Down"), radio, [55, 67, 43, 12]),
        (
            WRAP,
            button,
            w!("Wra&p around"),
            WS_GROUP | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            [104, 67, 80, 12],
        ),
        (FEEDBACK, label, w!(""), 0, [7, 85, 246, 12]),
        (
            FIND_BUTTON,
            button,
            w!("&Find"),
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [184, 7, 68, 14],
        ),
        (IDCANCEL, button, w!("&Close"), push, [184, 24, 68, 14]),
    ];
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    for (id, class, text, style, [x, y, width, height]) in controls {
        let mut rectangle = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        if unsafe { MapDialogRect(dialog, &mut rectangle) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let child = unsafe {
            CreateWindowExW(
                0,
                class,
                text,
                WS_CHILD | WS_VISIBLE | style,
                rectangle.left,
                rectangle.top,
                rectangle.right - rectangle.left,
                rectangle.bottom - rectangle.top,
                dialog,
                id as HMENU,
                instance,
                null_mut(),
            )
        };
        if child.is_null() {
            return Err(io::Error::last_os_error());
        }
        unsafe { SendMessageW(child, WM_SETFONT, font as usize, 0) };
    }
    Ok(())
}

fn update_range_controls(dialog: HWND) {
    let enabled = i32::from(checked(dialog, CUSTOM));
    unsafe {
        EnableWindow(GetDlgItem(dialog, RANGE_START), enabled);
        EnableWindow(GetDlgItem(dialog, RANGE_END), enabled);
    }
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: usize,
    _: isize,
) -> isize {
    if message == WM_CLOSE || message == WM_COMMAND && wparam as u16 == IDCANCEL as u16 {
        unsafe { ShowWindow(dialog, SW_HIDE) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match i32::from(wparam as u16) {
        NON_ASCII | ASCII | CUSTOM => update_range_controls(dialog),
        UNICODE => unsafe {
            let label = if checked(dialog, UNICODE) {
                w!("&Non-ASCII (128–1114111)")
            } else {
                w!("&Non-ASCII (128–255)")
            };
            SetDlgItemTextW(dialog, NON_ASCII, label);
        },
        IDOK | FIND_BUTTON => unsafe {
            PostMessageW(
                GetWindow(dialog, GW_OWNER),
                WM_COMMAND,
                usize::from(FIND),
                0,
            );
        },
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode_search::tests::{set_text, with_native_window};

    #[test]
    fn byte_search_selects_utf8_continuations_and_nul() {
        with_native_window(|window| {
            const SCI_GETANCHOR: u32 = 2009;
            let check = |anchor, caret| {
                assert_eq!(send(window, SCI_GETANCHOR, 0, 0), anchor);
                assert_eq!(send(window, SCI_GETCURRENTPOS, 0, 0), caret);
            };
            set_text(window, b"a\xc3\xa9\0z");
            send(window, SCI_GOTOPOS, 0, 0);
            assert!(select_character(window, 0xa9..=0xa9, false, false, false).unwrap());
            check(2, 3);
            assert!(select_character(window, 0..=0, false, false, false).unwrap());
            check(3, 4);
            assert!(select_character(window, 0xa9..=0xa9, true, false, false).unwrap());
            check(3, 2);
            assert!(!select_character(window, 0..=0, true, false, false).unwrap());
            assert!(select_character(window, 0..=0, true, true, false).unwrap());
            check(4, 3);

            send(window, SCI_GOTOPOS, 0, 0);
            assert!(select_character(window, 0xe9..=0xe9, false, false, true).unwrap());
            check(1, 3);
        });
    }
}
