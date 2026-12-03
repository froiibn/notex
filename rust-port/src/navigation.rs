#![allow(
    clippy::missing_const_for_thread_local,
    reason = "GNU Clippy flags the explicit const block on Windows"
)]

use std::cell::Cell;
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::Foundation::{HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::Controls::{CheckRadioButton, EM_SETLIMITTEXT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const GO_TO_LINE: u16 = 43004;
const APPLY_GO_TO: u16 = 2922;
pub const GO_TO_MATCHING_BRACE: u16 = 43009;
pub const SELECT_MATCHING_BRACES: u16 = 43053;
pub const BOOKMARK_MARKER: usize = 20;
pub const BOOKMARK_MARGIN: i32 = 2;
pub const BOOKMARK_COMMANDS: &[(u16, &str)] = &[
    (43005, "Toggle Bookmark"),
    (43006, "Next Bookmark"),
    (43007, "Previous Bookmark"),
    (43008, "Clear All Bookmarks"),
    (43018, "Cut Bookmarked Lines"),
    (43019, "Copy Bookmarked Lines"),
    (43020, "Paste to Bookmarked Lines"),
    (43021, "Remove Bookmarked Lines"),
    (43051, "Remove Unmarked Lines"),
    (43050, "Inverse Bookmark"),
];

const CF_UNICODETEXT: u32 = 13;
const BOOKMARK_MASK: isize = 1 << BOOKMARK_MARKER;
const SYMBOL_MASK: isize = 0x01ff_ffff;
const SC_MARK_BOOKMARK: isize = 31;
const SC_MARGIN_SYMBOL: isize = 0;
const STYLE_LINENUMBER: usize = 33;
const SCI_GETCHARAT: u32 = 2007;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GOTOLINE: u32 = 2024;
const SCI_GOTOPOS: u32 = 2025;
const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_MARKERDEFINE: u32 = 2040;
const SCI_MARKERSETFORE: u32 = 2041;
const SCI_MARKERSETBACK: u32 = 2042;
const SCI_MARKERADD: u32 = 2043;
const SCI_MARKERDELETE: u32 = 2044;
const SCI_MARKERDELETEALL: u32 = 2045;
const SCI_MARKERGET: u32 = 2046;
const SCI_MARKERNEXT: u32 = 2047;
const SCI_MARKERPREVIOUS: u32 = 2048;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETREADONLY: u32 = 2140;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_SETSEL: u32 = 2160;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_ENSUREVISIBLE: u32 = 2232;
const SCI_ENSUREVISIBLEENFORCEPOLICY: u32 = 2234;
const SCI_SETMARGINTYPEN: u32 = 2240;
const SCI_SETMARGINWIDTHN: u32 = 2242;
const SCI_SETMARGINMASKN: u32 = 2244;
const SCI_SETMARGINSENSITIVEN: u32 = 2246;
const SCI_SETMARGINS: u32 = 2252;
const SCI_GETMARGINS: u32 = 2253;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_LINELENGTH: u32 = 2350;
const SCI_BRACEMATCH: u32 = 2353;
const SCI_CHOOSECARETX: u32 = 2399;
const SCI_POSITIONBEFORE: u32 = 2417;
const SCI_POSITIONAFTER: u32 = 2418;
const SCI_DELETERANGE: u32 = 2645;
const SCI_SETTARGETRANGE: u32 = 2686;

pub fn is_command(id: u16) -> bool {
    matches!(
        id,
        GO_TO_LINE | APPLY_GO_TO | GO_TO_MATCHING_BRACE | SELECT_MATCHING_BRACES
    ) || BOOKMARK_COMMANDS.iter().any(|&(command, _)| command == id)
}

pub fn configure_editor(editor: HWND, show_bookmark_margin: bool) {
    let editor = Control(editor);
    let margin = BOOKMARK_MARGIN as usize;
    if editor.get(SCI_GETMARGINS, 0) <= margin {
        editor.simple_with(SCI_SETMARGINS, margin + 1);
    }
    editor.send(SCI_SETMARGINTYPEN, margin, SC_MARGIN_SYMBOL);
    editor.send(SCI_SETMARGINMASKN, margin, SYMBOL_MASK);
    editor.send(SCI_SETMARGINSENSITIVEN, margin, 1);
    set_bookmark_margin_visible(editor.0, show_bookmark_margin);
    editor.send(SCI_MARKERDEFINE, BOOKMARK_MARKER, SC_MARK_BOOKMARK);
    editor.send(SCI_MARKERSETFORE, BOOKMARK_MARKER, 0xff_ff_ff);
    editor.send(SCI_MARKERSETBACK, BOOKMARK_MARKER, 0xc2_68_23);
}

pub fn set_bookmark_margin_visible(hwnd: HWND, visible: bool) {
    let editor = Control(hwnd);
    let width = if visible {
        (editor.send(SCI_TEXTWIDTH, STYLE_LINENUMBER, c"M".as_ptr() as isize) + 6).max(14)
    } else {
        0
    };
    editor.send(SCI_SETMARGINWIDTHN, BOOKMARK_MARGIN as usize, width);
}

pub fn margin_click(editor: HWND, margin: i32, position: isize) -> bool {
    if margin != BOOKMARK_MARGIN || position < 0 {
        return false;
    }
    let editor = Control(editor);
    editor.toggle(editor.get(SCI_LINEFROMPOSITION, position as usize));
    true
}

pub fn bookmarks(editor: HWND) -> Vec<usize> {
    Control(editor).bookmarks()
}

pub fn restore_bookmarks(editor: HWND, lines: &[usize]) {
    let editor = Control(editor);
    editor.simple_with(SCI_MARKERDELETEALL, BOOKMARK_MARKER);
    let count = editor.get(SCI_GETLINECOUNT, 0);
    for &line in lines {
        if line < count && !editor.is_bookmarked(line) {
            editor.send(SCI_MARKERADD, line, BOOKMARK_MARKER as isize);
        }
    }
}

pub fn command(id: u16, owner: HWND, editor: HWND) -> io::Result<bool> {
    if !is_command(id) {
        return Ok(false);
    }
    let editor = Control(editor);
    if editor.0.is_null() {
        return Ok(true);
    }
    match id {
        GO_TO_LINE => go_to_dialog(owner, editor)?,
        APPLY_GO_TO => {
            if let Some((offset, destination)) = GO_TO_PENDING.take() {
                editor.go_to(offset, destination);
            }
        }
        GO_TO_MATCHING_BRACE | SELECT_MATCHING_BRACES => {
            editor.match_brace(id == SELECT_MATCHING_BRACES)
        }
        43005 => editor.toggle(editor.current_line()),
        43006 | 43007 => editor.next_bookmark(id == 43006),
        43008 => editor.simple_with(SCI_MARKERDELETEALL, BOOKMARK_MARKER),
        43019 => {
            let lines = editor.bookmarks();
            if !lines.is_empty() {
                write_clipboard(owner, &editor.bookmarked_text(&lines)?)?;
            }
        }
        43018 | 43020 | 43021 | 43051 if editor.get(SCI_GETREADONLY, 0) == 0 => {
            let lines = if id == 43051 {
                (0..editor.get(SCI_GETLINECOUNT, 0))
                    .filter(|&line| !editor.is_bookmarked(line))
                    .collect()
            } else {
                editor.bookmarks()
            };
            if lines.is_empty() {
                return Ok(true);
            }
            if id == 43020 {
                if let Some(text) = read_clipboard(owner)? {
                    editor.paste_bookmarks(&lines, &text)?;
                }
            } else {
                if id == 43018 {
                    // Do not remove anything unless the clipboard owns a copy.
                    write_clipboard(owner, &editor.bookmarked_text(&lines)?)?;
                }
                editor.remove_lines(&lines);
            }
        }
        43050 => {
            for line in 0..editor.get(SCI_GETLINECOUNT, 0) {
                editor.toggle(line);
            }
        }
        _ => {}
    }
    Ok(true)
}

#[derive(Clone, Copy)]
struct Control(HWND);

struct UndoGroup(Control);

impl UndoGroup {
    fn new(editor: Control) -> Self {
        editor.simple_with(SCI_BEGINUNDOACTION, 0);
        Self(editor)
    }
}

impl Drop for UndoGroup {
    fn drop(&mut self) {
        self.0.simple_with(SCI_ENDUNDOACTION, 0);
    }
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    bytes: *mut u8,
}

impl Control {
    fn send(self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.0, message, wparam, lparam) }
    }

    fn simple_with(self, message: u32, wparam: usize) {
        self.send(message, wparam, 0);
    }

    fn get(self, message: u32, wparam: usize) -> usize {
        self.send(message, wparam, 0).max(0) as usize
    }

    fn match_brace(self, select: bool) {
        let caret = self.get(SCI_GETCURRENTPOS, 0);
        // Prefer the preceding byte when braces touch, even if that brace is unmatched.
        let Some(brace) = caret
            .checked_sub(1)
            .into_iter()
            .chain(std::iter::once(caret))
            .find(|&position| {
                matches!(
                    self.get(SCI_GETCHARAT, position) as u8,
                    b'[' | b']' | b'(' | b')' | b'{' | b'}'
                )
            })
        else {
            return;
        };
        let Ok(opposite) = usize::try_from(self.send(SCI_BRACEMATCH, brace, 0)) else {
            return;
        };
        if select {
            self.send(
                SCI_SETSEL,
                brace.min(opposite),
                brace.max(opposite) as isize + 1,
            );
        } else {
            self.simple_with(SCI_GOTOPOS, opposite);
        }
        self.simple_with(SCI_CHOOSECARETX, 0);
    }

    fn current_line(self) -> usize {
        self.get(SCI_LINEFROMPOSITION, self.get(SCI_GETCURRENTPOS, 0))
    }

    fn is_bookmarked(self, line: usize) -> bool {
        self.send(SCI_MARKERGET, line, 0) & BOOKMARK_MASK != 0
    }

    fn toggle(self, line: usize) {
        if line >= self.get(SCI_GETLINECOUNT, 0) {
            return;
        }
        if self.is_bookmarked(line) {
            self.clear_line_bookmarks(line);
        } else {
            self.send(SCI_MARKERADD, line, BOOKMARK_MARKER as isize);
        }
    }

    fn clear_line_bookmarks(self, line: usize) {
        while self.is_bookmarked(line) {
            self.send(SCI_MARKERDELETE, line, BOOKMARK_MARKER as isize);
        }
    }

    fn bookmarks(self) -> Vec<usize> {
        let count = self.get(SCI_GETLINECOUNT, 0);
        let mut lines = Vec::new();
        let mut start = 0;
        while start < count {
            let line = self.send(SCI_MARKERNEXT, start, BOOKMARK_MASK);
            let Ok(line) = usize::try_from(line) else {
                break;
            };
            if line < start || line >= count {
                break;
            }
            lines.push(line);
            start = line + 1;
        }
        lines
    }

    fn next_bookmark(self, forward: bool) {
        let line = self.current_line();
        let count = self.get(SCI_GETLINECOUNT, 0);
        let (message, start, wrap) = if forward {
            (SCI_MARKERNEXT, (line + 1 < count).then_some(line + 1), 0)
        } else {
            (
                SCI_MARKERPREVIOUS,
                line.checked_sub(1),
                count.saturating_sub(1),
            )
        };
        let mut found = start.map_or(-1, |start| self.send(message, start, BOOKMARK_MASK));
        if found < 0 {
            found = self.send(message, wrap, BOOKMARK_MASK);
        }
        if let Ok(line) = usize::try_from(found) {
            self.simple_with(SCI_ENSUREVISIBLEENFORCEPOLICY, line);
            self.simple_with(SCI_GOTOLINE, line);
            self.simple_with(SCI_CHOOSECARETX, 0);
        }
    }

    fn bookmarked_text(self, lines: &[usize]) -> io::Result<String> {
        let mut bytes = Vec::new();
        for &line in lines {
            let start = self.get(SCI_POSITIONFROMLINE, line);
            let length = self.get(SCI_LINELENGTH, line);
            let old_len = bytes.len();
            bytes.resize(old_len + length + 1, 0);
            let mut range = TextRange {
                start: start as isize,
                end: (start + length) as isize,
                bytes: bytes[old_len..].as_mut_ptr(),
            };
            if self.send(SCI_GETTEXTRANGEFULL, 0, (&raw mut range) as isize) != length as isize {
                return Err(io::Error::other("Could not read the bookmarked lines"));
            }
            bytes.truncate(old_len + length);
        }
        if bytes.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Bookmarked text contains a NUL character",
            ));
        }
        String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    fn remove_lines(self, lines: &[usize]) {
        let _undo = UndoGroup::new(self);
        for &line in lines.iter().rev() {
            let start = self.get(SCI_POSITIONFROMLINE, line);
            let length = self.get(SCI_LINELENGTH, line);
            self.clear_line_bookmarks(line);
            if length > 0 {
                self.send(SCI_DELETERANGE, start, length as isize);
            }
        }
    }

    fn paste_bookmarks(self, lines: &[usize], text: &str) -> io::Result<()> {
        let _undo = UndoGroup::new(self);
        let pointer = if text.is_empty() {
            c"".as_ptr() as isize
        } else {
            text.as_ptr() as isize
        };
        for &line in lines.iter().rev() {
            let start = self.get(SCI_POSITIONFROMLINE, line);
            let end = self.get(SCI_GETLINEENDPOSITION, line);
            self.send(SCI_SETTARGETRANGE, start, end as isize);
            if self.send(SCI_REPLACETARGET, text.len(), pointer) != text.len() as isize {
                return Err(io::Error::other("Could not replace the bookmarked line"));
            }
        }
        Ok(())
    }

    fn go_to(self, offset: bool, value: i64) {
        if offset {
            let position = if value <= 0 {
                0
            } else {
                let value = (value as usize).min(self.get(SCI_GETTEXTLENGTH, 0));
                let before = self.get(SCI_POSITIONBEFORE, value);
                self.get(SCI_POSITIONAFTER, before)
            };
            self.simple_with(SCI_ENSUREVISIBLE, self.get(SCI_LINEFROMPOSITION, position));
            self.simple_with(SCI_GOTOPOS, position);
        } else {
            let line = value.saturating_sub(1);
            if line >= 0 && (line as usize) < self.get(SCI_GETLINECOUNT, 0) {
                self.simple_with(SCI_ENSUREVISIBLE, line as usize);
            }
            self.simple_with(SCI_GOTOLINE, line as usize);
        }
        self.simple_with(SCI_CHOOSECARETX, 0);
    }
}

struct Clipboard;

impl Clipboard {
    fn open(owner: HWND) -> io::Result<Self> {
        if unsafe { OpenClipboard(owner) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

struct ClipboardBlock(HGLOBAL);

impl Drop for ClipboardBlock {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GlobalFree(self.0) };
        }
    }
}

pub fn write_clipboard(owner: HWND, text: &str) -> io::Result<()> {
    write_clipboard_os(owner, OsStr::new(text))
}

pub fn write_clipboard_os(owner: HWND, text: &OsStr) -> io::Result<()> {
    let units: Vec<_> = text.encode_wide().chain([0]).collect();
    let mut memory =
        ClipboardBlock(unsafe { GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>()) });
    if memory.0.is_null() {
        return Err(io::Error::last_os_error());
    }
    let pointer = unsafe { GlobalLock(memory.0) }.cast::<u16>();
    if pointer.is_null() {
        return Err(io::Error::last_os_error());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), pointer, units.len());
        GlobalUnlock(memory.0);
    }
    let _clipboard = Clipboard::open(owner)?;
    if unsafe { EmptyClipboard() } == 0
        || unsafe { SetClipboardData(CF_UNICODETEXT, memory.0) }.is_null()
    {
        return Err(io::Error::last_os_error());
    }
    memory.0 = null_mut();
    Ok(())
}

fn read_clipboard(owner: HWND) -> io::Result<Option<String>> {
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
        return Ok(None);
    }
    let _clipboard = Clipboard::open(owner)?;
    let data = unsafe { GetClipboardData(CF_UNICODETEXT) };
    if data.is_null() {
        return Err(io::Error::last_os_error());
    }
    let length = unsafe { GlobalSize(data) } / size_of::<u16>();
    let pointer = unsafe { GlobalLock(data) }.cast::<u16>();
    if pointer.is_null() {
        return Err(io::Error::last_os_error());
    }
    let units = unsafe { std::slice::from_raw_parts(pointer, length) };
    let result = match units.iter().position(|&unit| unit == 0) {
        Some(end) => String::from_utf16(&units[..end])
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        None => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Clipboard text is not terminated",
        )),
    };
    unsafe { GlobalUnlock(data) };
    result
}

const DESTINATION: i32 = 1000;
const MODE_LINE: i32 = 1001;
const MODE_OFFSET: i32 = 1002;
const CURRENT: i32 = 1003;
const STATIC_ID: u16 = u16::MAX;

thread_local! {
    static GO_TO_DIALOG: Cell<HWND> = const { Cell::new(null_mut()) };
    static GO_TO_EDITOR: Cell<HWND> = const { Cell::new(null_mut()) };
    static GO_TO_OFFSET: Cell<bool> = const { Cell::new(false) };
    static GO_TO_PENDING: Cell<Option<(bool, i64)>> = const { Cell::new(None) };
}

pub fn go_to_dialog_handle() -> HWND {
    let dialog = GO_TO_DIALOG.get();
    if unsafe { IsWindowVisible(dialog) } != 0 {
        dialog
    } else {
        null_mut()
    }
}

pub fn update_go_to_editor(editor: HWND) {
    GO_TO_EDITOR.set(editor);
    let dialog = go_to_dialog_handle();
    if !dialog.is_null() {
        update_go_to_label(dialog);
    }
}

fn update_go_to_label(dialog: HWND) {
    let editor = Control(GO_TO_EDITOR.get());
    if editor.0.is_null() {
        return;
    }
    let (unit, current, maximum) = if GO_TO_OFFSET.get() {
        (
            "byte offset",
            editor.get(SCI_GETCURRENTPOS, 0),
            editor.get(SCI_GETTEXTLENGTH, 0).saturating_sub(1),
        )
    } else {
        (
            "line",
            editor.current_line() + 1,
            editor.get(SCI_GETLINECOUNT, 0),
        )
    };
    let text = format!("Current {unit}: {current}    Maximum: {maximum}");
    let text: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(dialog, CURRENT, text.as_ptr()) };
}

fn go_to_dialog(owner: HWND, editor: Control) -> io::Result<()> {
    GO_TO_EDITOR.set(editor.0);
    let mut dialog = GO_TO_DIALOG.get();
    if dialog.is_null() {
        let template = go_to_template();
        let instance = unsafe { GetModuleHandleW(null()) };
        dialog = unsafe {
            CreateDialogIndirectParamW(
                instance,
                template.as_ptr().cast(),
                owner,
                Some(go_to_proc),
                0,
            )
        };
        if dialog.is_null() {
            return Err(io::Error::last_os_error());
        }
        GO_TO_DIALOG.set(dialog);
    }
    update_go_to_label(dialog);
    unsafe {
        ShowWindow(dialog, SW_SHOW);
        SetForegroundWindow(dialog);
        SetFocus(GetDlgItem(dialog, DESTINATION));
    }
    Ok(())
}

fn hide_go_to_dialog(dialog: HWND) {
    unsafe {
        ShowWindow(dialog, SW_HIDE);
        SetDlgItemTextW(dialog, DESTINATION, windows_sys::core::w!(""));
    }
}

unsafe extern "system" fn go_to_proc(dialog: HWND, message: u32, wparam: usize, _: isize) -> isize {
    match message {
        WM_INITDIALOG => {
            crate::dark_mode::style_dialog(dialog);
            let checked = if GO_TO_OFFSET.get() {
                MODE_OFFSET
            } else {
                MODE_LINE
            };
            unsafe {
                CheckRadioButton(dialog, MODE_LINE, MODE_OFFSET, checked);
                SendMessageW(GetDlgItem(dialog, DESTINATION), EM_SETLIMITTEXT, 255, 0);
            }
            return 1;
        }
        WM_NCDESTROY => {
            GO_TO_DIALOG.set(null_mut());
            GO_TO_EDITOR.set(null_mut());
            GO_TO_PENDING.set(None);
        }
        WM_CLOSE => {
            hide_go_to_dialog(dialog);
            return 1;
        }
        _ => {}
    }
    if message != WM_COMMAND {
        return 0;
    }
    match i32::from(wparam as u16) {
        MODE_LINE | MODE_OFFSET => {
            GO_TO_OFFSET.set(i32::from(wparam as u16) == MODE_OFFSET);
            update_go_to_label(dialog);
        }
        IDOK => {
            let mut buffer = [0; 256];
            let count = unsafe {
                GetDlgItemTextW(
                    dialog,
                    DESTINATION,
                    buffer.as_mut_ptr(),
                    buffer.len() as i32,
                )
            } as usize;
            if let Some(value) = go_to_number(&buffer[..count]) {
                GO_TO_PENDING.set(Some((GO_TO_OFFSET.get(), value)));
                unsafe {
                    PostMessageW(
                        GetWindow(dialog, GW_OWNER),
                        WM_COMMAND,
                        usize::from(APPLY_GO_TO),
                        0,
                    );
                }
                hide_go_to_dialog(dialog);
            } else {
                unsafe { SetFocus(GetDlgItem(dialog, DESTINATION)) };
            }
        }
        IDCANCEL => hide_go_to_dialog(dialog),
        _ => return 0,
    }
    1
}

fn go_to_number(input: &[u16]) -> Option<i64> {
    if input.is_empty() {
        return None;
    }
    let text = String::from_utf16_lossy(input);
    let text = text.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (negative, digits) = match text.as_bytes() {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };
    let magnitude =
        digits
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .fold(0i64, |value, &digit| {
                let digit = i64::from(digit - b'0');
                if negative {
                    value.saturating_mul(10).saturating_sub(digit)
                } else {
                    value.saturating_mul(10).saturating_add(digit)
                }
            });
    (magnitude != -1).then_some(magnitude)
}

#[cfg(test)]
#[test]
fn go_to_uses_original_numeric_prefix_and_clamps_through_scintilla() {
    use crate::unicode_search::tests::{set_text, with_native_window};

    let parse = |input: &str| go_to_number(&input.encode_utf16().collect::<Vec<_>>());
    assert_eq!(parse(""), None);
    assert_eq!(parse("-1"), None);
    assert_eq!(parse(" +3tail"), Some(3));
    assert_eq!(parse("999999999999999999999999"), Some(i64::MAX));
    assert_eq!(parse("-999999999999999999999999"), Some(i64::MIN));
    with_native_window(|window| {
        let editor = Control(window);
        set_text(window, "aé\r\nz".as_bytes());
        for (offset, input, expected) in [
            (true, 2, 3),
            (true, 4, 5),
            (true, i64::MAX, 6),
            (false, i64::MAX, 6),
            (false, 0, 0),
        ] {
            editor.go_to(offset, input);
            assert_eq!(editor.get(SCI_GETCURRENTPOS, 0), expected);
        }
    });
}

fn go_to_template() -> Vec<u32> {
    let mut words = Vec::new();
    dword(
        &mut words,
        WS_POPUP
            | WS_CAPTION
            | WS_SYSMENU
            | DS_CENTER as u32
            | DS_MODALFRAME as u32
            | DS_SETFONT as u32,
    );
    dword(&mut words, 0);
    words.extend([7, 0, 0, 212, 79, 0, 0]);
    wide(&mut words, "Go To");
    words.push(9);
    wide(&mut words, "Segoe UI");

    let visible = WS_CHILD | WS_VISIBLE;
    let tab = visible | WS_TABSTOP;
    control(
        &mut words,
        visible,
        [8, 7, 196, 10],
        CURRENT as u16,
        0x82,
        "",
    );
    control(
        &mut words,
        tab | WS_GROUP | BS_AUTORADIOBUTTON as u32,
        [8, 22, 44, 12],
        MODE_LINE as u16,
        0x80,
        "&Line",
    );
    control(
        &mut words,
        visible | BS_AUTORADIOBUTTON as u32,
        [58, 22, 54, 12],
        MODE_OFFSET as u16,
        0x80,
        "&Offset",
    );
    control(
        &mut words,
        visible | WS_GROUP,
        [8, 41, 44, 10],
        STATIC_ID,
        0x82,
        "&Go to:",
    );
    control(
        &mut words,
        tab | WS_BORDER | ES_NUMBER as u32 | ES_AUTOHSCROLL as u32,
        [57, 38, 146, 14],
        DESTINATION as u16,
        0x81,
        "",
    );
    control(
        &mut words,
        tab | BS_DEFPUSHBUTTON as u32,
        [100, 57, 48, 14],
        IDOK as u16,
        0x80,
        "Go",
    );
    control(
        &mut words,
        tab,
        [155, 57, 48, 14],
        IDCANCEL as u16,
        0x80,
        "Cancel",
    );
    words
        .chunks(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16))
        .collect()
}

fn control(words: &mut Vec<u16>, style: u32, rect: [u16; 4], id: u16, class: u16, title: &str) {
    if !words.len().is_multiple_of(2) {
        words.push(0);
    }
    dword(words, style);
    dword(words, 0);
    words.extend(rect);
    words.extend([id, u16::MAX, class]);
    wide(words, title);
    words.push(0);
}

fn dword(words: &mut Vec<u16>, value: u32) {
    words.extend([value as u16, (value >> 16) as u16]);
}

fn wide(words: &mut Vec<u16>, text: &str) {
    words.extend(text.encode_utf16().chain([0]));
}
