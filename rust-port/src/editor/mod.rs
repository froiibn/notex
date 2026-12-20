use std::{cell::Cell, io, ptr, string::FromUtf8Error};

mod highlight;
pub use highlight::{OverrideFlags, Theme, UserLanguage, native_lexer};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    UI::WindowsAndMessaging::{
        CreateWindowExW, SendMessageW, WS_CHILD, WS_CLIPCHILDREN, WS_HSCROLL, WS_TABSTOP,
        WS_VISIBLE, WS_VSCROLL,
    },
};

// Message values come from the vendored scintilla/include/Scintilla.h.
const SCI_ADDTEXT: u32 = 2001;
const SCI_CLEARALL: u32 = 2004;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETANCHOR: u32 = 2009;
const SCI_GOTOPOS: u32 = 2025;
const SCI_GOTOLINE: u32 = 2024;
const SCI_REDO: u32 = 2011;
const SCI_SETUNDOCOLLECTION: u32 = 2012;
const SCI_SELECTALL: u32 = 2013;
const SCI_SETSAVEPOINT: u32 = 2014;
const SCI_SETEOLMODE: u32 = 2031;
const SCI_GETEOLMODE: u32 = 2030;
const SCI_CONVERTEOLS: u32 = 2029;
const SCI_SETCODEPAGE: u32 = 2037;
const SCI_STYLECLEARALL: u32 = 2050;
const SCI_STYLESETSIZE: u32 = 2055;
const SCI_STYLESETFONT: u32 = 2056;
const SCI_STYLESETCHECKMONOSPACED: u32 = 2254;
const SCI_GETCOLUMN: u32 = 2129;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETREADONLY: u32 = 2140;
const SCI_SETCURRENTPOS: u32 = 2141;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_GETMODIFY: u32 = 2159;
const SCI_SETSEL: u32 = 2160;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_EMPTYUNDOBUFFER: u32 = 2175;
const SCI_SETREADONLY: u32 = 2171;
const SCI_UNDO: u32 = 2176;
const SCI_CUT: u32 = 2177;
const SCI_COPY: u32 = 2178;
const SCI_COPYALLOWLINE: u32 = 2519;
const SCI_LINEDELETE: u32 = 2338;
const SCI_GETSELECTIONEMPTY: u32 = 2650;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_CHANGESELECTIONMODE: u32 = 2659;
const SC_SEL_RECTANGLE: u8 = 1;
const SC_SEL_LINES: u8 = 2;
const SC_SEL_THIN: u8 = 3;
const SCI_SETDRAGDROPENABLED: u32 = 2819;
const SCI_PASTE: u32 = 2179;
const SCI_GETTEXT: u32 = 2182;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_GETCHARAT: u32 = 2007;
const SCI_VISIBLEFROMDOCLINE: u32 = 2220;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_WRAPCOUNT: u32 = 2235;
const SCI_WORDSTARTPOSITION: u32 = 2266;
const SCI_WORDENDPOSITION: u32 = 2267;
const SCI_GETRANGEPOINTER: u32 = 2643;
const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_SETMARGINTYPEN: u32 = 2240;
const SCI_SETMARGINWIDTHN: u32 = 2242;
const SCI_GETMARGINWIDTHN: u32 = 2243;
const SCI_SETMARGINS: u32 = 2252;
const SCI_GETWRAPMODE: u32 = 2269;
const SCI_SETSCROLLWIDTH: u32 = 2274;
const SCI_GETSCROLLWIDTH: u32 = 2275;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETDOCPOINTER: u32 = 2358;
const SCI_LINESONSCREEN: u32 = 2370;
const SCI_CREATEDOCUMENT: u32 = 2375;
const SCI_ADDREFDOCUMENT: u32 = 2376;
const SCI_RELEASEDOCUMENT: u32 = 2377;
const SCI_SETXOFFSET: u32 = 2397;
const SCI_GETXOFFSET: u32 = 2398;
const SCI_FINDCOLUMN: u32 = 2456;
const SCI_POSITIONBEFORE: u32 = 2417;
const SCI_POSITIONAFTER: u32 = 2418;
const SCI_ENSUREVISIBLEENFORCEPOLICY: u32 = 2234;
const SCI_VERTICALCENTRECARET: u32 = 2619;
const SCI_SETFIRSTVISIBLELINE: u32 = 2613;

const SC_CP_UTF8: usize = 65_001;
const SC_EOL_CRLF: usize = 0;
const SC_EOL_CR: usize = 1;
const SC_EOL_LF: usize = 2;
const SC_MARGIN_NUMBER: isize = 1;
const STYLE_DEFAULT: usize = 32;
const STYLE_LINENUMBER: usize = 33;
const LINE_NUMBER_MARGIN: usize = 0;

pub const SCN_SAVEPOINTREACHED: u32 = 2002;
pub const SCN_SAVEPOINTLEFT: u32 = 2003;
pub const SCN_UPDATEUI: u32 = 2007;
pub const SCN_MODIFIED: u32 = 2008;
pub const SCN_PAINTED: u32 = 2013;
pub const SCN_ZOOM: u32 = 2018;
pub const SCN_FOCUSIN: u32 = 2028;

#[derive(Clone, Copy, Default, serde::Deserialize, serde::Serialize)]
pub struct ViewState {
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
    #[serde(default)]
    pub(crate) selection_mode: u8,
    pub(crate) first_line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_document_line: Option<usize>,
    #[serde(default)]
    pub(crate) wrap_offset: usize,
    #[serde(default)]
    pub(crate) wrap_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scroll_width: Option<usize>,
    pub(crate) x_offset: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DocumentRef(isize);

impl DocumentRef {
    pub(crate) fn from_loader(document: crate::editing_engine::OwnedDocument) -> Self {
        Self(document.into_raw())
    }
}

#[derive(Clone, Copy)]
struct PendingViewport {
    document: DocumentRef,
    wrapped: bool,
    line: usize,
    wrap_offset: usize,
    wrap_count: usize,
    attempts_left: u8,
}

const VIEWPORT_PAINT_ATTEMPTS: u8 = 8;

/// A Scintilla child window. The parent window owns the HWND and destroys it.
pub struct Editor {
    hwnd: HWND,
    pending_viewport: Cell<Option<PendingViewport>>,
    constant_line_number_width: Cell<bool>,
    show_line_numbers: Cell<bool>,
}

impl Editor {
    /// Register the Scintilla control once, before creating any editor windows.
    pub fn register(instance: HINSTANCE) -> io::Result<()> {
        if !crate::editing_engine::register(instance) {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// `register`, unless an earlier test did it. The tests of the engine release the class.
    #[cfg(test)]
    pub(crate) fn register_for_tests(instance: HINSTANCE) -> io::Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassInfoExW, WNDCLASSEXW};
        let mut class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, ..Default::default() };
        if unsafe { GetClassInfoExW(instance, windows_sys::w!("Scintilla"), &mut class) } != 0 {
            return Ok(());
        }
        Self::register(instance)
    }

    /// Create an editor on the parent window's GUI thread.
    pub fn create(parent: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("Scintilla"),
                ptr::null(),
                WS_CHILD | WS_CLIPCHILDREN | WS_HSCROLL | WS_TABSTOP | WS_VISIBLE | WS_VSCROLL,
                0,
                0,
                0,
                0,
                parent,
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }

        let editor = Self {
            hwnd,
            pending_viewport: Cell::new(None),
            constant_line_number_width: Cell::new(false),
            show_line_numbers: Cell::new(true),
        };
        editor.send(SCI_SETCODEPAGE, SC_CP_UTF8, 0);
        editor.send(
            SCI_STYLESETFONT,
            STYLE_DEFAULT,
            c"Consolas".as_ptr() as isize,
        );
        editor.send(SCI_STYLESETSIZE, STYLE_DEFAULT, 11);
        editor.check_monospaced();
        editor.send(SCI_STYLECLEARALL, 0, 0);
        editor.send(SCI_SETMARGINS, 1, 0);
        editor.send(SCI_SETMARGINTYPEN, LINE_NUMBER_MARGIN, SC_MARGIN_NUMBER);
        editor.refresh_line_number_margin();
        Ok(editor)
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Lets the engine measure printable ASCII arithmetically when the default font is
    /// monospaced instead of asking the system for each run: what makes long lines and
    /// wrapping large documents fast. Notepad++ sets it on both views for the same reason.
    /// `SCI_STYLERESETDEFAULT` clears it and `SCI_STYLECLEARALL` copies it to every style.
    fn check_monospaced(&self) {
        self.send(SCI_STYLESETCHECKMONOSPACED, STYLE_DEFAULT, 1);
    }

    pub fn current_word(&self, max_bytes: usize) -> String {
        let mut start = self.send(SCI_GETSELECTIONSTART, 0, 0).max(0) as usize;
        let mut end = self.send(SCI_GETSELECTIONEND, 0, 0).max(0) as usize;
        if start == end {
            start = self.send(SCI_WORDSTARTPOSITION, start, 1).max(0) as usize;
            end = self.send(SCI_WORDENDPOSITION, end, 1).max(0) as usize;
        }
        self.text_fragment(start, end, max_bytes)
    }

    pub fn current_line_text(&self, max_bytes: usize) -> String {
        self.current_line_text_with_offset(max_bytes).0
    }

    pub fn first_line_text(&self, max_bytes: usize) -> String {
        let end = self.send(SCI_GETLINEENDPOSITION, 0, 0).max(0) as usize;
        let length = self.char_boundary(end.min(max_bytes));
        if length == 0 {
            return String::new();
        }
        #[repr(C)]
        struct TextRange {
            start: isize,
            end: isize,
            bytes: *mut u8,
        }
        let mut bytes = vec![0; length + 1];
        let mut range = TextRange {
            start: 0,
            end: length as isize,
            bytes: bytes.as_mut_ptr(),
        };
        if self.send(SCI_GETTEXTRANGEFULL, 0, (&raw mut range) as isize) != length as isize {
            return String::new();
        }
        bytes.truncate(length);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub(crate) fn current_line_text_with_offset(&self, max_bytes: usize) -> (String, usize) {
        let caret = self.send(SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
        let line = self.send(SCI_LINEFROMPOSITION, caret, 0).max(0) as usize;
        let start = self.send(SCI_POSITIONFROMLINE, line, 0).max(0) as usize;
        let end = usize::try_from(self.send(SCI_POSITIONFROMLINE, line + 1, 0))
            .unwrap_or_else(|_| self.len());
        (
            self.text_fragment(start, end, max_bytes),
            caret.saturating_sub(start),
        )
    }

    fn text_fragment(&self, start: usize, end: usize, max_bytes: usize) -> String {
        let end = self.char_boundary(end.min(start.saturating_add(max_bytes)));
        let length = end.saturating_sub(start);
        if length == 0 {
            return String::new();
        }
        let pointer = self.send(SCI_GETRANGEPOINTER, start, length as isize) as *const u8;
        if pointer.is_null() {
            return String::new();
        }
        // The pointer remains valid until the next message to this document.
        let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
        let end = bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    // Tabs hold one reference per document, in addition to any attached views.
    pub fn retain_current_document(&self) -> DocumentRef {
        let document = self.send(SCI_GETDOCPOINTER, 0, 0);
        self.send(SCI_ADDREFDOCUMENT, 0, document);
        DocumentRef(document)
    }

    pub fn create_document(&self) -> io::Result<DocumentRef> {
        self.create_document_with_options(0)
    }

    pub fn create_unstyled_document(&self) -> io::Result<DocumentRef> {
        const SC_DOCUMENTOPTION_STYLES_NONE: isize = 1;
        self.create_document_with_options(SC_DOCUMENTOPTION_STYLES_NONE)
    }

    fn create_document_with_options(&self, options: isize) -> io::Result<DocumentRef> {
        let document = self.send(SCI_CREATEDOCUMENT, 0, options);
        if document == 0 {
            return Err(io::Error::other("Scintilla could not create a document"));
        }
        Ok(DocumentRef(document))
    }

    pub fn attach_document(&self, document: DocumentRef) -> bool {
        if self.send(SCI_GETDOCPOINTER, 0, 0) != document.0 {
            self.pending_viewport.set(None);
            self.send(SCI_SETDOCPOINTER, 0, document.0);
            true
        } else {
            false
        }
    }

    pub fn detach_document(&self) {
        self.pending_viewport.set(None);
        self.send(SCI_SETDOCPOINTER, 0, 0);
    }

    pub fn release_document(&self, document: DocumentRef) {
        self.send(SCI_RELEASEDOCUMENT, 0, document.0);
    }

    pub fn view_state(&self) -> ViewState {
        let first_line = self.send(SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
        let document_line = self.send(SCI_DOCLINEFROMVISIBLE, first_line, 0).max(0) as usize;
        let visible = self.send(SCI_VISIBLEFROMDOCLINE, document_line, 0).max(0) as usize;
        // Opening a large file can switch away before the unwrapped view paints.
        let unwrapping = self.pending_viewport.get().filter(|pending| {
            !pending.wrapped && self.send(SCI_GETDOCPOINTER, 0, 0) == pending.document.0
        });
        ViewState {
            anchor: self.send(SCI_GETANCHOR, 0, 0).max(0) as usize,
            caret: self.send(SCI_GETCURRENTPOS, 0, 0).max(0) as usize,
            selection_mode: self.send(SCI_GETSELECTIONMODE, 0, 0) as u8,
            first_line,
            first_document_line: Some(unwrapping.map_or(document_line, |pending| pending.line)),
            wrap_offset: unwrapping.map_or(first_line.saturating_sub(visible), |_| 0),
            wrap_count: unwrapping.map_or_else(
                || self.send(SCI_WRAPCOUNT, document_line, 0).max(1) as usize,
                |_| 1,
            ),
            scroll_width: Some(self.send(SCI_GETSCROLLWIDTH, 0, 0).max(1) as usize),
            x_offset: self.send(SCI_GETXOFFSET, 0, 0).max(0) as usize,
        }
    }

    pub fn restore_view(&self, view: ViewState) {
        self.pending_viewport.set(None);
        let line = self.send(SCI_GETLINECOUNT, 0, 0).saturating_sub(1).max(0) as usize;
        let wrapped = self.send(SCI_GETWRAPMODE, 0, 0) != 0;
        let anchor = self.char_boundary(view.anchor);
        let caret = self.char_boundary(view.caret);
        self.send(SCI_SETSEL, anchor, caret as isize);
        match view.selection_mode {
            SC_SEL_RECTANGLE | SC_SEL_THIN => {
                // Changing to rectangle takes both endpoints from the stream range.
                self.send(SCI_CHANGESELECTIONMODE, usize::from(SC_SEL_RECTANGLE), 0);
                if view.selection_mode == SC_SEL_THIN {
                    self.send(SCI_CHANGESELECTIONMODE, usize::from(SC_SEL_THIN), 0);
                }
                // Rebuild the native rows without enabling keyboard selection extension.
                self.send(SCI_SETCURRENTPOS, caret, 0);
            }
            SC_SEL_LINES => {
                self.send(SCI_CHANGESELECTIONMODE, usize::from(SC_SEL_LINES), 0);
            }
            _ => {}
        }
        let first_visible = if let Some(document_line) = view.first_document_line {
            let pending = PendingViewport {
                document: DocumentRef(self.send(SCI_GETDOCPOINTER, 0, 0)),
                wrapped,
                line: document_line.min(line),
                wrap_offset: view.wrap_offset,
                wrap_count: view.wrap_count,
                attempts_left: VIEWPORT_PAINT_ATTEMPTS,
            };
            if wrapped {
                self.pending_viewport.set(Some(pending));
            }
            self.viewport_display_line(pending).0
        } else {
            // Older native snapshots stored a display line rather than a document line.
            let last = self.send(SCI_VISIBLEFROMDOCLINE, line, 0).max(0) as usize;
            let wraps = self.send(SCI_WRAPCOUNT, line, 0).max(1) as usize;
            view.first_line.min(last.saturating_add(wraps - 1))
        };
        if !wrapped {
            // A document without a saved width starts narrow and widens to its lines,
            // as the original's default position does, rather than keeping the last one's.
            let width = view.scroll_width.unwrap_or(1);
            self.send(SCI_SETSCROLLWIDTH, width.clamp(1, i32::MAX as usize), 0);
            self.send(SCI_SETXOFFSET, view.x_offset.min(i32::MAX as usize), 0);
        }
        self.send(SCI_SETFIRSTVISIBLELINE, first_visible, 0);
    }

    pub fn prepare_unwrap(&self) {
        if self.send(SCI_GETWRAPMODE, 0, 0) != 0 {
            let first = self.send(SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
            let line = self.send(SCI_DOCLINEFROMVISIBLE, first, 0).max(0) as usize;
            self.pending_viewport.set(Some(PendingViewport {
                document: DocumentRef(self.send(SCI_GETDOCPOINTER, 0, 0)),
                wrapped: false,
                line,
                wrap_offset: 0,
                wrap_count: 1,
                attempts_left: VIEWPORT_PAINT_ATTEMPTS,
            }));
        }
    }

    pub fn restore_view_after_paint(&self) {
        let Some(mut pending) = self.pending_viewport.take() else {
            return;
        };
        if self.send(SCI_GETDOCPOINTER, 0, 0) != pending.document.0
            || (self.send(SCI_GETWRAPMODE, 0, 0) != 0) != pending.wrapped
            || pending.line >= self.send(SCI_GETLINECOUNT, 0, 0).max(0) as usize
        {
            return;
        }
        let (target, matching_wrap) = self.viewport_display_line(pending);
        let visible = self.send(SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
        if visible != target {
            self.send(SCI_SETFIRSTVISIBLELINE, target, 0);
        }
        pending.attempts_left -= 1;
        // Scintilla may finish wrapping in several paints. Never reuse a saved
        // subline if the line no longer wraps to the same number of display lines.
        if pending.attempts_left != 0 && (!matching_wrap || visible != target) {
            self.pending_viewport.set(Some(pending));
        }
    }

    fn viewport_display_line(&self, pending: PendingViewport) -> (usize, bool) {
        let display = self.send(SCI_VISIBLEFROMDOCLINE, pending.line, 0).max(0) as usize;
        let wraps = self.send(SCI_WRAPCOUNT, pending.line, 0).max(1) as usize;
        if pending.wrap_count == wraps {
            (
                display.saturating_add(pending.wrap_offset.min(wraps - 1)),
                true,
            )
        } else {
            (display, pending.wrap_offset == 0)
        }
    }

    fn char_boundary(&self, position: usize) -> usize {
        let length = self.len();
        let mut position = position.min(length);
        while position > 0
            && position < length
            && (self.send(SCI_GETCHARAT, position, 0) as u8 & 0xc0) == 0x80
        {
            position -= 1;
        }
        if position > 0
            && position < length
            && self.send(SCI_GETCHARAT, position, 0) == isize::from(b'\n')
            && self.send(SCI_GETCHARAT, position - 1, 0) == isize::from(b'\r')
        {
            position -= 1;
        }
        position
    }

    pub fn set_text(&self, text: &str) {
        self.set_text_with_default_eol(text, SC_EOL_CRLF);
    }

    pub fn set_text_with_default_eol(&self, text: &str, default_eol: usize) {
        let read_only = self.is_read_only();
        if read_only {
            self.set_read_only(false);
        }
        self.send(SCI_SETCODEPAGE, SC_CP_UTF8, 0);
        self.send(SCI_SETUNDOCOLLECTION, 0, 0);
        self.send(SCI_CLEARALL, 0, 0);
        if !text.is_empty() {
            // The explicit length keeps embedded NUL characters in the document.
            self.send(SCI_ADDTEXT, text.len(), text.as_ptr() as isize);
        }
        self.set_eol_for_text(text, default_eol);
        self.send(SCI_SETSEL, 0, 0);
        self.send(SCI_SETUNDOCOLLECTION, 1, 0);
        self.send(SCI_EMPTYUNDOBUFFER, 0, 0);
        self.mark_saved();
        if read_only {
            self.set_read_only(true);
        }
        self.refresh_line_number_margin();
    }

    pub fn is_read_only(&self) -> bool {
        self.send(SCI_GETREADONLY, 0, 0) != 0
    }

    pub fn set_read_only(&self, read_only: bool) {
        self.send(SCI_SETREADONLY, usize::from(read_only), 0);
    }

    pub fn text(&self) -> Result<String, FromUtf8Error> {
        String::from_utf8(self.bytes())
    }

    pub fn bytes(&self) -> Vec<u8> {
        let length = self.send(SCI_GETTEXTLENGTH, 0, 0) as usize;
        let mut text = vec![0; length + 1];
        let copied = self.send(SCI_GETTEXT, length, text.as_mut_ptr() as isize) as usize;
        text.truncate(copied);
        text
    }

    pub fn set_plugin_bytes(&self, bytes: &[u8], utf8: bool) {
        let read_only = self.is_read_only();
        if read_only {
            self.set_read_only(false);
        }
        self.send(SCI_SETCODEPAGE, if utf8 { SC_CP_UTF8 } else { 0 }, 0);
        self.send(SCI_SETUNDOCOLLECTION, 0, 0);
        self.send(SCI_CLEARALL, 0, 0);
        if !bytes.is_empty() {
            self.send(SCI_ADDTEXT, bytes.len(), bytes.as_ptr() as isize);
        }
        self.send(SCI_SETSEL, 0, 0);
        self.send(SCI_SETUNDOCOLLECTION, 1, 0);
        self.send(SCI_EMPTYUNDOBUFFER, 0, 0);
        self.mark_saved();
        if read_only {
            self.set_read_only(true);
        }
        self.refresh_line_number_margin();
    }

    fn set_eol_for_text(&self, text: &str, default_eol: usize) {
        let bytes = text.as_bytes();
        let eol = match bytes.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
            Some(index) if bytes[index] == b'\n' => SC_EOL_LF,
            Some(index) if bytes.get(index + 1) != Some(&b'\n') => SC_EOL_CR,
            Some(_) => SC_EOL_CRLF,
            None => default_eol,
        };
        self.send(SCI_SETEOLMODE, eol, 0);
    }

    pub fn is_modified(&self) -> bool {
        self.send(SCI_GETMODIFY, 0, 0) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> usize {
        self.send(SCI_GETTEXTLENGTH, 0, 0).max(0) as usize
    }

    pub fn eol_mode(&self) -> isize {
        self.send(SCI_GETEOLMODE, 0, 0)
    }

    pub fn convert_eol(&self, mode: usize) {
        self.set_eol_mode(mode);
        self.send(SCI_CONVERTEOLS, mode, 0);
    }

    pub fn set_eol_mode(&self, mode: usize) {
        self.send(SCI_SETEOLMODE, mode, 0);
    }

    pub fn mark_saved(&self) {
        self.send(SCI_SETSAVEPOINT, 0, 0);
    }

    pub fn caret_line_column(&self) -> (usize, usize) {
        let position = self.send(SCI_GETCURRENTPOS, 0, 0) as usize;
        let line = self.send(SCI_LINEFROMPOSITION, position, 0) as usize;
        let column = self.send(SCI_GETCOLUMN, position, 0) as usize;
        (line + 1, column + 1)
    }

    pub fn go_to_position(&self, position: usize) {
        self.send(SCI_GOTOPOS, self.char_boundary(position), 0);
    }

    pub fn go_to_startup_line(&self, line: usize, column: Option<usize>) {
        let line = line.min(isize::MAX as usize);
        if let Some(column) = column {
            let position = self.send(
                SCI_FINDCOLUMN,
                line,
                column.min(isize::MAX as usize) as isize,
            );
            self.send(SCI_GOTOPOS, position.max(0) as usize, 0);
        } else {
            self.send(SCI_GOTOLINE, line, 0);
        }
        self.center_startup_caret();
    }

    pub fn go_to_startup_position(&self, position: usize) -> usize {
        let position = if position == 0 {
            0
        } else {
            let before = self.send(SCI_POSITIONBEFORE, position.min(self.len()), 0);
            self.send(SCI_POSITIONAFTER, before.max(0) as usize, 0)
                .max(0) as usize
        };
        self.send(SCI_GOTOPOS, position, 0);
        self.center_startup_caret();
        position
    }

    fn center_startup_caret(&self) {
        self.pending_viewport.set(None);
        let position = self.send(SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
        let line = self.send(SCI_LINEFROMPOSITION, position, 0).max(0) as usize;
        self.send(SCI_ENSUREVISIBLEENFORCEPOLICY, line, 0);
        self.send(SCI_VERTICALCENTRECARET, 0, 0);
    }

    pub fn set_line_number_width_mode(&self, mode: isize) -> bool {
        if !matches!(mode, 0 | 1) {
            return false;
        }
        self.constant_line_number_width.set(mode == 1);
        self.refresh_line_number_margin();
        true
    }

    pub fn line_number_width_mode(&self) -> isize {
        self.constant_line_number_width.get() as isize
    }

    pub fn set_line_numbers_visible(&self, visible: bool) {
        self.show_line_numbers.set(visible);
        self.refresh_line_number_margin();
    }

    pub fn refresh_line_number_margin(&self) {
        if !self.show_line_numbers.get() {
            if self.send(SCI_GETMARGINWIDTHN, LINE_NUMBER_MARGIN, 0) != 0 {
                self.send(SCI_SETMARGINWIDTHN, LINE_NUMBER_MARGIN, 0);
            }
            return;
        }
        let (line, minimum_digits) = if self.constant_line_number_width.get() {
            (self.send(SCI_GETLINECOUNT, 0, 0), 4)
        } else if self.send(SCI_GETWRAPMODE, 0, 0) != 0 {
            // Wrapped text is laid out again whenever the margin narrows the text area. A
            // width that followed the visible lines would re-wrap the whole document each
            // time scrolling crossed a power of ten, and Ctrl+End in a large wrapped file
            // would land where the last line no longer is. Follow the line count instead.
            (self.send(SCI_GETLINECOUNT, 0, 0), 3)
        } else {
            let first = self.send(SCI_GETFIRSTVISIBLELINE, 0, 0).max(0);
            let visible = self.send(SCI_LINESONSCREEN, 0, 0).max(0);
            let last = first.saturating_add(visible).saturating_add(1);
            (self.send(SCI_DOCLINEFROMVISIBLE, last as usize, 0), 3)
        };
        let digits = ((line.max(1) as usize).ilog10() as isize + 1).max(minimum_digits);
        let digit_width = self.send(SCI_TEXTWIDTH, STYLE_LINENUMBER, c"8".as_ptr() as isize);
        let width = 8 + digits * digit_width;
        if width != self.send(SCI_GETMARGINWIDTHN, LINE_NUMBER_MARGIN, 0) {
            self.send(SCI_SETMARGINWIDTHN, LINE_NUMBER_MARGIN, width);
        }
    }

    pub fn undo(&self) {
        self.send(SCI_UNDO, 0, 0);
    }

    pub fn redo(&self) {
        self.send(SCI_REDO, 0, 0);
    }

    pub fn cut(&self, allow_line: bool) {
        if self.is_read_only() {
            return;
        }
        if self.send(SCI_GETSELECTIONEMPTY, 0, 0) == 0 {
            self.send(SCI_CUT, 0, 0);
        } else if allow_line {
            self.send(SCI_COPYALLOWLINE, 0, 0);
            self.send(SCI_LINEDELETE, 0, 0);
        }
    }

    pub fn copy(&self, allow_line: bool) {
        if self.send(SCI_GETSELECTIONEMPTY, 0, 0) == 0 {
            self.send(SCI_COPY, 0, 0);
        } else if allow_line {
            self.send(SCI_COPYALLOWLINE, 0, 0);
        }
    }

    pub fn set_selection_drag(&self, enabled: bool) {
        self.send(SCI_SETDRAGDROPENABLED, usize::from(enabled), 0);
    }

    pub fn paste(&self) {
        self.send(SCI_PASTE, 0, 0);
    }

    pub fn select_all(&self) {
        self.send(SCI_SELECTALL, 0, 0);
    }

    fn send(&self, message: u32, wparam: usize, lparam: isize) -> isize {
        // Scintilla consumes pointer parameters synchronously on this GUI thread.
        unsafe { SendMessageW(self.hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{DestroyWindow, MoveWindow, WS_POPUP},
    };

    const SCI_SETTEXT: u32 = 2181;
    const SCI_SETWRAPMODE: u32 = 2268;
    const SCI_STYLEGETCHECKMONOSPACED: u32 = 2255;

    fn with_editor(test: impl FnOnce(&Editor)) {
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        Editor::register_for_tests(instance).unwrap();
        let parent = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("Static"),
                ptr::null(),
                WS_POPUP,
                0,
                0,
                640,
                480,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        assert!(!parent.is_null());
        let editor = Editor::create(parent, instance).unwrap();
        unsafe { MoveWindow(editor.hwnd(), 0, 0, 640, 480, 0) };
        test(&editor);
        unsafe { DestroyWindow(parent) };
    }

    #[test]
    fn printable_ascii_of_a_monospaced_font_is_measured_without_the_system() {
        with_editor(|editor| {
            // Copied from the default style to every style by SCI_STYLECLEARALL.
            for style in [STYLE_DEFAULT, 0, 1] {
                assert_eq!(editor.send(SCI_STYLEGETCHECKMONOSPACED, style, 0), 1, "style {style}");
            }
        });
    }

    #[test]
    fn wrapped_line_numbers_keep_their_width_while_scrolling() {
        with_editor(|editor| {
            let text = std::ffi::CString::new("line\n".repeat(200_000)).unwrap();
            editor.send(SCI_SETTEXT, 0, text.as_ptr() as isize);
            let width_at = |line: usize| {
                editor.send(SCI_SETFIRSTVISIBLELINE, line, 0);
                editor.refresh_line_number_margin();
                editor.send(SCI_GETMARGINWIDTHN, LINE_NUMBER_MARGIN, 0)
            };
            // Unwrapped, the width follows the visible line numbers, as in Notepad++.
            assert!(width_at(0) < width_at(199_000));
            // Wrapped, a change of width would wrap the whole document again.
            editor.send(SCI_SETWRAPMODE, 1, 0);
            let wrapped = width_at(0);
            assert_eq!(wrapped, width_at(199_000));
            assert_eq!(wrapped, width_at(0));
            editor.send(SCI_SETWRAPMODE, 0, 0);
            assert!(width_at(0) < wrapped);
        });
    }
}
