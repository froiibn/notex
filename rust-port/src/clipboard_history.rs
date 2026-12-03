use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::ptr::null;

use windows_sys::Win32::Foundation::{HGLOBAL, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub const TOGGLE: u16 = 42052;
pub const PASTE_SELECTED: u16 = 424;
const CF_UNICODETEXT: u32 = 13;
const TITLE: i32 = 701;
const LIST: i32 = 702;
const CLEAR: u16 = 703;
const HIDE: u16 = 704;
const RETRY_TIMER: usize = 1;
const RETRY_COUNT: u8 = 3;
const MAX_ENTRIES: usize = 64;
const MAX_UTF16_UNITS: usize = 512 * 1024;
const MAX_HISTORY_BYTES: usize = 4 * 1024 * 1024;
const PREVIEW_CHARS: usize = 160;

pub struct ClipboardHistory {
    window: HWND,
}

impl ClipboardHistory {
    pub fn create(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let template = HistoryTemplate {
            header: DLGTEMPLATE {
                style: WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | DS_CONTROL as u32,
                dwExtendedStyle: WS_EX_CONTROLPARENT,
                ..Default::default()
            },
            menu: 0,
            class: 0,
            title: 0,
        };
        let window = unsafe {
            CreateDialogIndirectParamW(instance, &template.header, owner, Some(history_proc), 0)
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        if let Err(error) = create_controls(window, instance) {
            unsafe { DestroyWindow(window) };
            return Err(error);
        }
        let state = Box::new(RefCell::new(History::default()));
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(state) as _);
            SendMessageW(window, DM_SETDEFID, IDOK as usize, 0);
        }
        Ok(Self { window })
    }

    pub fn hwnd(&self) -> HWND {
        self.window
    }

    pub fn set_tracking(&self, enabled: bool) -> io::Result<()> {
        let state = unsafe { history_state(self.window).as_ref() }
            .ok_or_else(|| io::Error::other("Clipboard history panel is unavailable"))?;
        let mut state = state.try_borrow_mut().map_err(io::Error::other)?;
        state.set_tracking(self.window, enabled)
    }

    pub fn layout(&self, bounds: RECT, dpi: u32) {
        let width = (bounds.right - bounds.left).max(0);
        let height = (bounds.bottom - bounds.top).max(0);
        let scale = |value| value * dpi.clamp(48, 768) as i32 / 96;
        let margin = scale(3);
        let title = scale(17);
        let row = scale(23);
        let button = ((width - 4 * margin).max(0) / 3).min(scale(64));
        unsafe { MoveWindow(self.window, bounds.left, bounds.top, width, height, 1) };
        for (id, x, y, width, height) in [
            (TITLE, margin, margin, (width - 2 * margin).max(0), title),
            (IDOK, margin, title, button, row),
            (i32::from(CLEAR), 2 * margin + button, title, button, row),
            (i32::from(HIDE), 3 * margin + 2 * button, title, button, row),
            (
                LIST,
                0,
                title + row + margin,
                width,
                (height - title - row - margin).max(0),
            ),
        ] {
            unsafe { MoveWindow(item(self.window, id), x, y, width, height, 1) };
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let state = unsafe { history_state(self.window).as_ref() }?
            .try_borrow()
            .ok()?;
        state.entries.get(selected(self.window)?).cloned()
    }
}

#[derive(Default)]
struct History {
    entries: VecDeque<String>,
    tracking: bool,
    registered: bool,
    privacy: Option<PrivacyFormats>,
    last_sequence: u32,
    retries: u8,
}

impl History {
    fn set_tracking(&mut self, window: HWND, enabled: bool) -> io::Result<()> {
        if enabled == self.tracking {
            return Ok(());
        }
        if enabled {
            self.privacy = Some(PrivacyFormats::register()?);
            // Start with the next update. Reopening the panel does not capture
            // data copied while monitoring was disabled.
            self.last_sequence = unsafe { GetClipboardSequenceNumber() };
            if !self.registered {
                if unsafe { AddClipboardFormatListener(window) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                self.registered = true;
            }
            self.tracking = true;
        } else {
            self.tracking = false;
            unsafe { KillTimer(window, RETRY_TIMER) };
            if self.registered {
                if unsafe { RemoveClipboardFormatListener(window) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                self.registered = false;
            }
        }
        Ok(())
    }

    fn clipboard_update(&mut self, window: HWND, retry: bool) {
        let Some(privacy) = self.privacy.filter(|_| self.tracking) else {
            return;
        };
        if !retry {
            self.retries = RETRY_COUNT;
        }
        let sequence = unsafe { GetClipboardSequenceNumber() };
        if sequence != 0 && sequence == self.last_sequence {
            unsafe { KillTimer(window, RETRY_TIMER) };
            return;
        }
        match read_text(window, privacy) {
            Ok(text) => {
                self.last_sequence = sequence;
                unsafe { KillTimer(window, RETRY_TIMER) };
                if let Some(text) = text {
                    self.record(window, text);
                }
            }
            Err(()) if self.retries > 0 => {
                self.retries -= 1;
                unsafe { SetTimer(window, RETRY_TIMER, 25, None) };
            }
            Err(()) => {
                unsafe { KillTimer(window, RETRY_TIMER) };
            }
        }
    }

    fn record(&mut self, window: HWND, text: String) {
        let duplicate = self.entries.iter().position(|entry| *entry == text);
        if duplicate == Some(0) {
            return;
        }
        let list = item(window, LIST);
        let label: Vec<_> = preview(&text).encode_utf16().chain([0]).collect();
        if send(list, LB_INSERTSTRING, 0, label.as_ptr() as isize) < 0 {
            return;
        }
        if let Some(index) = duplicate {
            self.entries.remove(index);
            send(list, LB_DELETESTRING, index + 1, 0);
        }
        self.entries.push_front(text);
        let mut bytes: usize = self.entries.iter().map(String::len).sum();
        while self.entries.len() > MAX_ENTRIES || bytes > MAX_HISTORY_BYTES {
            let index = self.entries.len() - 1;
            if let Some(old) = self.entries.pop_back() {
                bytes -= old.len();
            }
            send(list, LB_DELETESTRING, index, 0);
        }
    }

    fn clear(&mut self, window: HWND) {
        self.entries.clear();
        send(item(window, LIST), LB_RESETCONTENT, 0, 0);
    }
}

fn preview(text: &str) -> String {
    let mut characters = text.chars();
    let mut preview: String = characters
        .by_ref()
        .take(PREVIEW_CHARS)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    if characters.next().is_some() {
        preview.push('…');
    } else if preview.trim().is_empty() {
        preview = "(whitespace)".to_owned();
    }
    preview
}

#[derive(Clone, Copy)]
struct PrivacyFormats {
    exclude: u32,
    include: u32,
}

impl PrivacyFormats {
    fn register() -> io::Result<Self> {
        let exclude =
            unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
        if exclude == 0 {
            return Err(io::Error::last_os_error());
        }
        let include = unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) };
        if include == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { exclude, include })
    }

    fn permits(self) -> bool {
        if unsafe { IsClipboardFormatAvailable(self.exclude) } != 0 {
            return false;
        }
        if unsafe { IsClipboardFormatAvailable(self.include) } == 0 {
            return true;
        }
        let Some(data) = LockedBlock::get(self.include) else {
            return false;
        };
        data.len >= size_of::<u32>() && unsafe { data.pointer.cast::<u32>().read_unaligned() } == 1
    }
}

struct OpenGuard;

impl Drop for OpenGuard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

struct LockedBlock {
    handle: HGLOBAL,
    pointer: *const u8,
    len: usize,
}

impl LockedBlock {
    fn get(format: u32) -> Option<Self> {
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return None;
        }
        let len = unsafe { GlobalSize(handle) };
        let pointer = unsafe { GlobalLock(handle) }.cast::<u8>();
        if pointer.is_null() {
            return None;
        }
        Some(Self {
            handle,
            pointer,
            len,
        })
    }
}

impl Drop for LockedBlock {
    fn drop(&mut self) {
        unsafe { GlobalUnlock(self.handle) };
    }
}

fn read_text(window: HWND, privacy: PrivacyFormats) -> Result<Option<String>, ()> {
    if unsafe { OpenClipboard(window) } == 0 {
        return Err(());
    }
    let _guard = OpenGuard;
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 || !privacy.permits() {
        return Ok(None);
    }
    let Some(data) = LockedBlock::get(CF_UNICODETEXT) else {
        return Ok(None);
    };
    let length = (data.len / size_of::<u16>()).min(MAX_UTF16_UNITS + 1);
    // GlobalLock returns aligned storage, bounded by GlobalSize. A terminator
    // must appear inside the capped slice before the text is accepted.
    let units = unsafe { std::slice::from_raw_parts(data.pointer.cast::<u16>(), length) };
    Ok(decode_text(units))
}

fn decode_text(units: &[u16]) -> Option<String> {
    let end = units
        .iter()
        .take(MAX_UTF16_UNITS + 1)
        .position(|&unit| unit == 0)?;
    if end == 0 {
        return None;
    }
    String::from_utf16(&units[..end]).ok()
}

#[repr(C, align(4))]
struct HistoryTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_controls(window: HWND, instance: HINSTANCE) -> io::Result<()> {
    let list_style = WS_TABSTOP | WS_VSCROLL | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32;
    let controls = [
        (TITLE, w!("STATIC"), w!("Clipboard History"), 0, 0),
        (
            IDOK,
            w!("BUTTON"),
            w!("&Paste"),
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            0,
        ),
        (i32::from(CLEAR), w!("BUTTON"), w!("C&lear"), WS_TABSTOP, 0),
        (i32::from(HIDE), w!("BUTTON"), w!("Close"), WS_TABSTOP, 0),
        (LIST, w!("LISTBOX"), w!("Clipboard entries"), list_style, 0),
    ];
    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    for (id, class, label, style, extended) in controls {
        let control = unsafe {
            CreateWindowExW(
                extended,
                class,
                label,
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                window,
                id as usize as HMENU,
                instance,
                null(),
            )
        };
        if control.is_null() {
            return Err(io::Error::last_os_error());
        }
        send(control, WM_SETFONT, font as usize, 0);
    }
    Ok(())
}

unsafe extern "system" fn history_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    _: LPARAM,
) -> isize {
    let pointer = history_state(window);
    if pointer.is_null() {
        return 0;
    }
    if message == WM_NCDESTROY {
        let state = unsafe { Box::from_raw(pointer) };
        if state.borrow().registered {
            unsafe { RemoveClipboardFormatListener(window) };
        }
        unsafe {
            KillTimer(window, RETRY_TIMER);
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        }
        return 0;
    }
    let Ok(mut state) = (unsafe { &*pointer }).try_borrow_mut() else {
        return 0;
    };
    let command = wparam as u16;
    match message {
        WM_CLIPBOARDUPDATE => state.clipboard_update(window, false),
        WM_TIMER if wparam == RETRY_TIMER => state.clipboard_update(window, true),
        WM_CLOSE => post_owner(window, TOGGLE),
        WM_COMMAND if command == HIDE || command == IDCANCEL as u16 => {
            post_owner(window, TOGGLE);
        }
        WM_COMMAND if command == CLEAR => state.clear(window),
        WM_COMMAND
            if command == IDOK as u16
                || (command == LIST as u16 && (wparam >> 16) as u32 == LBN_DBLCLK) =>
        {
            if selected(window).is_some() {
                post_owner(window, PASTE_SELECTED);
            }
        }
        _ => return 0,
    }
    1
}

fn post_owner(window: HWND, command: u16) {
    unsafe { PostMessageW(GetParent(window), WM_COMMAND, command.into(), 0) };
}

fn selected(window: HWND) -> Option<usize> {
    usize::try_from(send(item(window, LIST), LB_GETCURSEL, 0, 0)).ok()
}

fn history_state(window: HWND) -> *mut RefCell<History> {
    unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) as *mut RefCell<History> }
}

fn item(window: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(window, id) }
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
