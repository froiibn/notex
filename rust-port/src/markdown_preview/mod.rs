mod images;
mod render;

use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    io,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::OnceLock,
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::InvalidateRect,
        System::{
            LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            Ole::{OleInitialize, OleUninitialize},
        },
        UI::{
            Controls::{
                Dialogs::{FR_DOWN, FR_MATCHCASE},
                EM_GETFIRSTVISIBLELINE, EM_LINEINDEX, EM_LINESCROLL, EM_REPLACESEL, EM_SETREADONLY, EM_SETRECT,
            },
            Input::KeyboardAndMouse::SetFocus,
            Shell::SHCreateMemStream,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    dpi,
    editor::Editor,
    workbench::{self, Palette},
};

use images::{Image, Images, Source};

pub const COMMAND: u16 = 44183;
pub const FULL_COMMAND: u16 = 44190;
pub const REFRESH_TIMER: usize = 7;
pub const IMAGE_TIMER: usize = 8;
pub const DELAY: u32 = 85;
const REFRESH_QUEUED: *const u16 = w!("notex.MarkdownRefreshQueued");
const MAX_DOCUMENT_BYTES: isize = 4 * 1024 * 1024;
const SCI_GETLENGTH: u32 = 2006;
const EM_EXLINEFROMCHAR: u32 = WM_USER + 54;
const EM_EXSETSEL: u32 = WM_USER + 55;
const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
const EM_GETSCROLLPOS: u32 = WM_USER + 221;
const EM_SETSCROLLPOS: u32 = WM_USER + 222;
const EM_SETUNDOLIMIT: u32 = WM_USER + 82;
const EM_FINDTEXTEXW: u32 = WM_USER + 124;
const EM_STREAMIN: u32 = WM_USER + 73;
const EM_INSERTIMAGE: u32 = WM_USER + 314;
const SF_RTF: usize = 2;

#[derive(Default)]
pub struct Preview {
    window: HWND,
    visible: Cell<bool>,
    dirty: Cell<bool>,
    width: Cell<i32>,
    /// First character in view before the text was laid out in another width.
    anchor: Cell<Option<isize>>,
    page: RefCell<Option<Page>>,
    images: RefCell<Images>,
}

struct Page {
    document: usize,
    path: Option<PathBuf>,
    frame: render::Frame,
}

thread_local! { static SOURCE_EDITED: Cell<bool> = const { Cell::new(false) }; }

/// Notes that the text of a document changed. `take_source_edit` reports it once.
pub fn note_source_edit() {
    SOURCE_EDITED.set(true);
}

pub fn take_source_edit() -> bool {
    SOURCE_EDITED.replace(false)
}

/// Gives the keyboard to `window`. The preview would scroll to its caret, which is not
/// where the reader is, so its place is kept.
pub fn focus(window: HWND, preview: HWND) {
    let mut scroll = POINT::default();
    let reading = window == preview;
    if reading {
        send(window, EM_GETSCROLLPOS, 0, &raw mut scroll as isize);
    }
    unsafe { SetFocus(window) };
    if reading {
        send(window, EM_SETSCROLLPOS, 0, &raw const scroll as isize);
    }
}

pub fn queue_refresh(owner: HWND) {
    let preview = unsafe { GetDlgItem(owner, i32::from(COMMAND)) };
    if !preview.is_null()
        && unsafe { IsWindowVisible(preview) != 0 }
        && unsafe { GetPropW(owner, REFRESH_QUEUED) }.is_null()
        && unsafe { SetTimer(owner, REFRESH_TIMER, DELAY, None) } != 0
    {
        unsafe { SetPropW(owner, REFRESH_QUEUED, 1 as _) };
    }
}

pub fn cancel_refresh(owner: HWND) {
    unsafe {
        KillTimer(owner, REFRESH_TIMER);
        RemovePropW(owner, REFRESH_QUEUED);
    }
}

impl Preview {
    pub fn enabled(&self) -> bool {
        !self.window.is_null()
    }

    pub fn hwnd(&self) -> HWND {
        self.window
    }

    pub fn select_all(&self) {
        let all = Range { first: 0, last: -1 };
        send(self.window, EM_EXSETSEL, 0, &raw const all as isize);
    }

    pub fn visible(&self) -> bool {
        self.visible.get()
    }

    pub fn open(&mut self, owner: HWND) -> io::Result<()> {
        if self.enabled() {
            return Ok(());
        }
        static RICH_EDIT: OnceLock<Result<usize, i32>> = OnceLock::new();
        if let Err(error) = *RICH_EDIT.get_or_init(|| {
            let module = unsafe {
                LoadLibraryExW(w!("Msftedit.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32)
            };
            if module.is_null() {
                Err(io::Error::last_os_error().raw_os_error().unwrap_or(126))
            } else {
                Ok(module as usize)
            }
        }) {
            return Err(io::Error::from_raw_os_error(error));
        }
        let result = unsafe { OleInitialize(null()) };
        if result < 0 {
            return Err(io::Error::from_raw_os_error(result));
        }
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("RICHEDIT50W"),
                null(),
                WS_CHILD
                    | WS_CLIPSIBLINGS
                    | WS_VSCROLL
                    | WS_TABSTOP
                    | ES_MULTILINE as u32
                    | ES_READONLY as u32,
                0,
                0,
                0,
                0,
                owner,
                usize::from(COMMAND) as HMENU,
                null_mut(),
                null(),
            )
        };
        if window.is_null() {
            let error = io::Error::last_os_error();
            unsafe { OleUninitialize() };
            return Err(error);
        }
        self.window = window;
        send(window, EM_SETUNDOLIMIT, 0, 0);
        self.dirty.set(true);
        Ok(())
    }

    pub fn close(&mut self) {
        if !self.enabled() {
            return;
        }
        if unsafe { IsWindow(self.window) } != 0 {
            unsafe { DestroyWindow(self.window) };
        }
        self.window = null_mut();
        self.visible.set(false);
        self.width.set(0);
        self.page.replace(None);
        self.images.replace(Images::default());
        unsafe { OleUninitialize() };
    }

    /// Beside the source the text fills the width the user chose. `full` leaves a twentieth
    /// of the width on each side, and at least the room of the button at the left edge.
    pub fn layout(&self, bounds: RECT, dpi: u32, visible: bool, full: bool) -> bool {
        if !self.enabled() {
            return false;
        }
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let visible = visible && width > 0 && height > 0;
        let old_visible = self.visible.replace(visible);
        if !visible {
            if old_visible {
                unsafe {
                    ShowWindow(self.window, SW_HIDE);
                    SetWindowTextW(self.window, w!(""));
                }
                self.page.replace(None);
                self.images.replace(Images::default());
                self.width.set(0);
            }
            return false;
        }
        if old_visible && self.anchor.get().is_none() {
            let line = send(self.window, EM_GETFIRSTVISIBLELINE, 0, 0);
            self.anchor.set((line > 0).then(|| send(self.window, EM_LINEINDEX, line as usize, 0)));
        }
        workbench::move_child(self.window, bounds.left, bounds.top, width, height);
        let mut client = RECT::default();
        unsafe { GetClientRect(self.window, &mut client) };
        let padding = if full {
            dpi::scale(30, dpi).max(client.right / 20)
        } else {
            dpi::scale(14, dpi)
        };
        let format = RECT {
            left: padding,
            top: dpi::scale(10, dpi),
            right: (client.right - padding).max(padding + 1),
            bottom: client.bottom,
        };
        send(self.window, EM_SETRECT, 0, &raw const format as isize);
        if !old_visible {
            unsafe { ShowWindow(self.window, SW_SHOWNA) };
        }
        // The scroll bar appears once the text is longer than the window. Tables and images
        // leave its room from the start, so their right edge is not cut off then.
        let bar = dpi::scale(17, dpi);
        let width = ((width - bar - 2 * padding) * 1440 / dpi as i32).max(360);
        let changed = self.width.replace(width) != width;
        if !changed {
            self.anchor.set(None);
        }
        !old_visible || changed
    }

    pub fn appearance(&self, palette: Palette) {
        if self.enabled() {
            send(self.window, EM_SETBKGNDCOLOR, 0, palette.surface as isize);
            crate::native_scrollbars::apply(
                self.window,
                crate::native_scrollbars::Style::new(palette.surface, palette),
            );
        }
    }

    pub fn mark_dirty(&self) {
        self.dirty.set(true);
    }

    pub fn update(
        &self,
        doc: usize,
        path: Option<&Path>,
        editor: &Editor,
        palette: Palette,
    ) -> io::Result<bool> {
        if !self.visible() {
            return Ok(false);
        }
        let mut images = self.images.borrow_mut();
        let new_images = images.collect();
        let mut page = self.page.borrow_mut();
        let preserve_scroll = page.as_ref().is_some_and(|old| old.document == doc);
        if !preserve_scroll {
            *images = Images::default();
        }
        let new_text = self.dirty.replace(false) || !preserve_scroll;
        if new_text {
            let text = if send(editor.hwnd(), SCI_GETLENGTH, 0, 0) > MAX_DOCUMENT_BYTES {
                crate::ui_text::tr("Markdown preview is available for files up to 4 MB.").into_owned()
            } else {
                editor
                    .text()
                    .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
            };
            let frame = render::document(&text, self.width.get(), palette);
            *page = Some(Page {
                document: doc,
                path: path.map(Path::to_path_buf),
                frame,
            });
        }
        if let Some(page) = page.as_ref()
            && (new_text || new_images) {
                images.request(
                    page.frame
                        .images
                        .iter()
                        .filter_map(|image| Source::resolve(&image.url, page.path.as_deref())),
                );
                self.paint(page, &images, preserve_scroll)?;
            }
        Ok(images.pending())
    }

    fn paint(&self, page: &Page, images: &Images, preserve_scroll: bool) -> io::Result<()> {
        let window = self.window;
        let mut scroll = POINT::default();
        if preserve_scroll {
            send(window, EM_GETSCROLLPOS, 0, &raw mut scroll as isize);
        }
        send(window, WM_SETREDRAW, 0, 0);
        send(window, EM_SETREADONLY, 0, 0);
        let mut bytes = page.frame.rtf.as_bytes();
        let mut stream = EditStream {
            cookie: &raw mut bytes as usize,
            error: 0,
            callback: read_rtf,
        };
        send(window, EM_STREAMIN, SF_RTF, &raw mut stream as isize);
        let error = stream.error;
        if error == 0 {
            for mark in &page.frame.images {
                let Some(range) = find_text(window, &mark.token) else {
                    continue;
                };
                send(window, EM_EXSETSEL, 0, &raw const range as isize);
                let image = Source::resolve(&mark.url, page.path.as_deref())
                    .and_then(|source| images.get(&source));
                if !image.is_some_and(|image| {
                    insert_image(window, self.width.get(), image, &mark.alternate)
                }) {
                    let caption = if mark.alternate.is_empty() {
                        "Image".to_owned()
                    } else {
                        format!("[{}]", mark.alternate)
                    };
                    let caption = wide(&caption);
                    send(window, EM_REPLACESEL, 0, caption.as_ptr() as isize);
                }
            }
        }
        let start = Range { first: 0, last: 0 };
        send(window, EM_EXSETSEL, 0, &raw const start as isize);
        send(window, EM_SETSCROLLPOS, 0, &raw const scroll as isize);
        if let Some(anchor) = self.anchor.take().filter(|_| preserve_scroll) {
            let line = send(window, EM_EXLINEFROMCHAR, 0, anchor);
            let first = send(window, EM_GETFIRSTVISIBLELINE, 0, 0);
            send(window, EM_LINESCROLL, 0, line - first);
        }
        send(window, EM_SETREADONLY, 1, 0);
        send(window, WM_SETREDRAW, 1, 0);
        unsafe { InvalidateRect(window, null(), 0) };
        if error == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(error as i32))
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.close();
    }
}

// Richedit.h uses 4-byte packing for EDITSTREAM, including on x64 and ARM64.
#[repr(C, packed(4))]
struct EditStream {
    cookie: usize,
    error: u32,
    callback: unsafe extern "system" fn(usize, *mut u8, i32, *mut i32) -> u32,
}

unsafe extern "system" fn read_rtf(
    cookie: usize,
    destination: *mut u8,
    count: i32,
    written: *mut i32,
) -> u32 {
    let bytes = unsafe { &mut *(cookie as *mut &[u8]) };
    let count = bytes.len().min(count.max(0) as usize);
    unsafe {
        destination.copy_from_nonoverlapping(bytes.as_ptr(), count);
        *written = count as i32;
    }
    *bytes = &bytes[count..];
    0
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Range {
    first: i32,
    last: i32,
}

#[repr(C)]
struct FindText {
    range: Range,
    text: *const u16,
    found: Range,
}

fn find_text(window: HWND, text: &str) -> Option<Range> {
    let text = wide(text);
    let mut search = FindText {
        range: Range { first: 0, last: -1 },
        text: text.as_ptr(),
        found: Range::default(),
    };
    (send(
        window,
        EM_FINDTEXTEXW,
        (FR_DOWN | FR_MATCHCASE) as usize,
        &raw mut search as isize,
    ) >= 0)
        .then_some(search.found)
}

#[repr(C)]
struct ImageParameters {
    width: i32,
    height: i32,
    ascent: i32,
    alignment: i32,
    alternate: *const u16,
    stream: *mut c_void,
}

#[repr(C)]
struct UnknownVtable {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

fn insert_image(window: HWND, width: i32, image: &Image, alternate: &str) -> bool {
    let stream = unsafe { SHCreateMemStream(image.bytes.as_ptr(), image.bytes.len() as u32) };
    if stream.is_null() {
        return false;
    }
    let width = (image.width as u64 * 2540 / 96)
        .min(width as u64 * 2540 / 1440)
        .max(1);
    let height = (width * image.height as u64 / image.width as u64)
        .min(i32::MAX as u64)
        .max(1);
    let alternate = wide(alternate);
    let params = ImageParameters {
        width: width as i32,
        height: height as i32,
        ascent: 0,
        alignment: 24,
        alternate: alternate.as_ptr(),
        stream,
    };
    let result = send(window, EM_INSERTIMAGE, 0, &raw const params as isize);
    let vtable = unsafe { &**stream.cast::<*const UnknownVtable>() };
    unsafe { (vtable.release)(stream) };
    result == 0
}

fn wide(value: &str) -> Vec<u16> {
    value
        .encode_utf16()
        .map(|unit| if unit == 0 { 0xfffd } else { unit })
        .chain([0])
        .collect()
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
