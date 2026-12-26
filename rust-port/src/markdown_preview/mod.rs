mod edit;
mod images;
mod live;
mod render;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod window_tests;

use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    io,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    rc::Rc,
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
            Controls::{EM_GETFIRSTVISIBLELINE, EM_LINEINDEX, EM_LINESCROLL, EM_SETREADONLY, EM_SETRECT},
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

pub use edit::{Format, List};
pub use live::{
    EDIT_COMMAND, FIRST_STYLE, FORMAT_BOLD, FORMAT_BULLET, FORMAT_CHANGED, FORMAT_CODE, FORMAT_ITALIC, FORMAT_LINK, FORMAT_NUMBER,
    FORMAT_STRIKE, FORMAT_TASK, MORE_MENU, STYLE_MENU, shortcut,
};
pub use render::{BOLD, CODE, ITALIC, LINK, STRIKE};

use edit::{Model, Settings};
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
const EM_STREAMIN: u32 = WM_USER + 73;
/// Text cannot be dragged into or out of the preview.
const ES_NOOLEDRAGDROP: u32 = 8;
const EM_INSERTIMAGE: u32 = WM_USER + 314;
const SF_RTF: usize = 2;

#[derive(Default)]
pub struct Preview {
    view: Rc<View>,
}

/// The state of the window, which its own messages reach while the application is busy.
#[derive(Default)]
struct View {
    window: Cell<HWND>,
    /// The editor of the document on screen.
    editor: Cell<HWND>,
    document: Cell<isize>,
    visible: Cell<bool>,
    dirty: Cell<bool>,
    width: Cell<i32>,
    /// First character in view before the text was laid out in another width.
    anchor: Cell<Option<isize>>,
    page: RefCell<Option<Page>>,
    images: RefCell<Images>,
    /// The user turned editing on for this document.
    editing: Cell<bool>,
    /// The document on screen can be edited now.
    live: Cell<bool>,
    /// An input method is writing.
    composing: Cell<bool>,
    /// First half of a character that arrives in two messages.
    high: Cell<u16>,
    /// The style for the next typed text, when the user chose one without a selection.
    style: Cell<Option<u8>>,
    selection: Cell<(usize, usize)>,
    format: Cell<Format>,
    own_edit: Cell<bool>,
    /// A change is on its way from the model to the editor and the control.
    busy: Cell<bool>,
}

struct Page {
    document: usize,
    path: Option<PathBuf>,
    model: edit::Model,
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
        !self.hwnd().is_null()
    }

    pub fn hwnd(&self) -> HWND {
        self.view.window.get()
    }

    pub fn select_all(&self) {
        let all = Range { first: 0, last: -1 };
        send(self.hwnd(), EM_EXSETSEL, 0, &raw const all as isize);
    }

    pub fn visible(&self) -> bool {
        self.view.visible.get()
    }

    pub fn open(&mut self, owner: HWND) -> io::Result<()> {
        if self.enabled() {
            return Ok(());
        }
        let view = &self.view;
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
                    | ES_NOOLEDRAGDROP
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
        view.window.set(window);
        live::attach(view, window);
        send(window, EM_SETUNDOLIMIT, 0, 0);
        view.dirty.set(true);
        Ok(())
    }

    pub fn close(&mut self) {
        if !self.enabled() {
            return;
        }
        if unsafe { IsWindow(self.hwnd()) } != 0 {
            unsafe { DestroyWindow(self.hwnd()) };
        }
        let view = &self.view;
        view.window.set(null_mut());
        view.live.set(false);
        view.composing.set(false);
        view.visible.set(false);
        view.width.set(0);
        view.page.replace(None);
        view.images.replace(Images::default());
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
        let view = &self.view;
        let old_visible = view.visible.replace(visible);
        if !visible {
            if old_visible {
                unsafe {
                    ShowWindow(self.hwnd(), SW_HIDE);
                    SetWindowTextW(self.hwnd(), w!(""));
                }
                view.page.replace(None);
                view.live.set(false);
                view.images.replace(Images::default());
                view.width.set(0);
            }
            return false;
        }
        if old_visible && view.anchor.get().is_none() {
            let line = send(self.hwnd(), EM_GETFIRSTVISIBLELINE, 0, 0);
            view.anchor.set((line > 0).then(|| send(self.hwnd(), EM_LINEINDEX, line as usize, 0)));
        }
        workbench::move_child(self.hwnd(), bounds.left, bounds.top, width, height);
        let mut client = RECT::default();
        unsafe { GetClientRect(self.hwnd(), &mut client) };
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
        send(self.hwnd(), EM_SETRECT, 0, &raw const format as isize);
        if !old_visible {
            unsafe { ShowWindow(self.hwnd(), SW_SHOWNA) };
        }
        // The scroll bar appears once the text is longer than the window. Tables and images
        // leave its room from the start, so their right edge is not cut off then.
        let bar = dpi::scale(17, dpi);
        let width = ((width - bar - 2 * padding) * 1440 / dpi as i32).max(360);
        let changed = view.width.replace(width) != width;
        if !changed {
            view.anchor.set(None);
        }
        !old_visible || changed
    }

    pub fn appearance(&self, palette: Palette) {
        if self.enabled() {
            send(self.hwnd(), EM_SETBKGNDCOLOR, 0, palette.surface as isize);
            crate::native_scrollbars::apply(
                self.hwnd(),
                crate::native_scrollbars::Style::new(palette.surface, palette),
            );
        }
    }

    pub fn mark_dirty(&self) {
        self.view.dirty.set(true);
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
        let view = &self.view;
        if view.composing.get() || view.busy.get() {
            // The text of the input method is not in the source yet.
            return Ok(true);
        }
        view.editor.set(editor.hwnd());
        view.document.set(live::document(editor.hwnd()));
        let new_images = view.images.borrow_mut().collect();
        let same_document = view.page.borrow().as_ref().is_some_and(|old| old.document == doc);
        if !same_document {
            view.images.replace(Images::default());
        }
        let dirty = view.dirty.replace(false) || !same_document;
        if !dirty && !new_images {
            return Ok(view.images.borrow().pending());
        }
        let selection = view.selected();
        let mut before = None;
        let mut changed = new_images;
        if dirty {
            let large = send(editor.hwnd(), SCI_GETLENGTH, 0, 0) > MAX_DOCUMENT_BYTES;
            let text = if large {
                crate::ui_text::tr("Markdown preview is available for files up to 4 MB.").into_owned()
            } else {
                editor
                    .text()
                    .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
            };
            let live = view.editing.get() && live::can_edit(editor.hwnd());
            let mut page = view.page.borrow_mut();
            let old = page.as_ref().filter(|_| same_document);
            let settings = Settings {
                eol: match editor.eol_mode() {
                    1 => "\r",
                    2 => "\n",
                    _ => "\r\n",
                },
                width: view.width.get(),
                palette,
                images: old.map(|old| Rc::clone(&old.model.settings.images)).unwrap_or_default(),
            };
            // An edit made here is on screen already.
            if view.live.replace(live) != live || !old.is_some_and(|old| old.model.source == text && old.model.settings == settings) {
                changed = true;
                let model = if live { Model::new(text, settings) } else { Model::view(text, settings) };
                before = page.replace(Page { document: doc, path: path.map(Path::to_path_buf), model })
                    .filter(|_| same_document)
                    .map(|page| page.model);
            }
        }
        if changed {
            if before.is_none() && view.live.get() && same_document {
                // An image that has arrived takes the place of its text.
                before = view.page.borrow().as_ref().map(|page| page.model.clone());
            }
            view.load_images(None);
            let failed = view.paint_page(same_document)?;
            if !failed.is_empty() {
                view.load_images(Some(&failed));
                view.paint_page(same_document)?;
            }
            view.restore(before.as_ref(), selection);
        }
        Ok(view.images.borrow().pending())
    }
}

impl View {
    /// Asks for the images of the page and shows the ones that are there, except `failed`.
    fn load_images(&self, failed: Option<&[String]>) {
        let (mut page, mut images) = (self.page.borrow_mut(), self.images.borrow_mut());
        let Some(page) = page.as_mut() else { return };
        let path = page.path.clone();
        let resolve = |url: &str| Source::resolve(url, path.as_deref());
        images.request(page.model.frame.images.iter().filter_map(|image| resolve(&image.url)));
        let shown = page.model.frame.images.iter()
            .filter(|image| resolve(&image.url).is_some_and(|source| images.get(&source).is_some()))
            .filter(|image| !failed.is_some_and(|failed| failed.contains(&image.url)))
            .map(|image| image.url.clone())
            .collect();
        page.model.show_images(&shown);
    }

    fn paint_page(&self, preserve_scroll: bool) -> io::Result<Vec<String>> {
        match self.page.borrow().as_ref() {
            Some(page) => self.paint(page, &self.images.borrow(), preserve_scroll),
            None => Ok(Vec::new()),
        }
    }

    fn paint(&self, page: &Page, images: &Images, preserve_scroll: bool) -> io::Result<Vec<String>> {
        let window = self.window.get();
        let mut scroll = POINT::default();
        if preserve_scroll {
            send(window, EM_GETSCROLLPOS, 0, &raw mut scroll as isize);
        }
        send(window, WM_SETREDRAW, 0, 0);
        send(window, EM_SETREADONLY, 0, 0);
        let result = stream(window, &page.model.frame.rtf);
        let mut failed = Vec::new();
        if result.is_ok() {
            for mark in &page.model.frame.images {
                if page.model.frame.text.get(mark.at) != Some(&render::OBJECT) {
                    continue;
                }
                let range = Range { first: mark.at as i32, last: mark.at as i32 + 1 };
                send(window, EM_EXSETSEL, 0, &raw const range as isize);
                let image = Source::resolve(&mark.url, page.path.as_deref())
                    .and_then(|source| images.get(&source));
                if !image.is_some_and(|image| insert_image(window, self.width.get(), image, &mark.alternate)) {
                    failed.push(mark.url.clone());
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
        send(window, EM_SETREADONLY, usize::from(!self.live.get()), 0);
        send(window, WM_SETREDRAW, 1, 0);
        unsafe { InvalidateRect(window, null(), 0) };
        result.map(|()| failed)
    }
}

/// Replaces the content of the control.
fn stream(window: HWND, rtf: &str) -> io::Result<()> {
    let mut bytes = rtf.as_bytes();
    let mut stream = EditStream { cookie: &raw mut bytes as usize, error: 0, callback: read_rtf };
    send(window, EM_STREAMIN, SF_RTF, &raw mut stream as isize);
    match stream.error {
        0 => Ok(()),
        error => Err(io::Error::from_raw_os_error(error as i32)),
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
