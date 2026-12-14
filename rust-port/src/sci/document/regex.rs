// `RegexSearchBase` on the product's regular expression engine: what the C++ bridge
// `engine/rust_regex_search.cxx` does between Scintilla's Document and
// `native_regex_controller`, for the Document of this module.
//
// The controller owns compilation, matching, continuation and replacement. It remembers
// documents by address, so this engine watches each document the controller refers to: the
// one of the last match (0), and those the 8-bit (1) and UTF-8 (2) captures point into. All
// three report the document's deletion, which makes the controller forget it. Only the
// first reports modifications, which decide whether the next search continues the last one.
//
// Ownership: the document owns its engine and its watchers, a watcher shares the controller
// with the engine and refers to the document only weakly, so there is no cycle and an engine
// can be dropped before or after the documents it searched. A search reads the document
// through `&Document` and notifies nobody, so the controller is never borrowed when a
// watcher runs, also when another watcher searches from inside its notification.

#[cfg(test)]
#[path = "sci_regex_tests.rs"]
mod sci_regex_tests;

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::{DocModification, DocWatcher, Document, DocumentError, RegexSearchBase, Status, WatcherList, CP_UTF8};
use crate::native_regex_controller::{document_id, Controller, RegexDocument};
use crate::sci::{Position, RuntimeError};

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)] // GNU Windows lowers this to dynamic TLS.
    static EXCEPTION_MESSAGE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Why the last search, or a substitution after it, failed in any document of this thread;
/// empty when it did not. The bridge's `g_exceptionMessage`, which
/// `SCI_GETBOOSTREGEXERRMSG` returns.
pub fn exception_message() -> Vec<u8> {
    EXCEPTION_MESSAGE.with_borrow(Vec::clone)
}

/// The bytes up to the first NUL: the bridge receives C strings.
fn c_string(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&ch| ch == 0).unwrap_or(text.len())]
}

impl RegexDocument for Document {
    fn byte_at(&self, position: Position) -> u8 {
        self.char_at(position)
    }
    fn next_position(&self, position: Position) -> Position {
        Document::next_position(self, position, 1)
    }
    fn position_outside_char(&self, position: Position) -> Position {
        self.move_position_outside_char(position, 1, false)
    }
    fn length(&self) -> Position {
        Document::length(self)
    }
    fn code_page(&self) -> i32 {
        Document::code_page(self)
    }
    fn copy_range(&self, position: Position, output: &mut [u8]) {
        self.get_char_range(output, position);
    }
}

/// The document a watcher is registered with.
struct Watched {
    document: *const Document,
    list: Weak<WatcherList>,
}

struct Watcher {
    /// Which document of the controller this follows (`Controller::document`).
    mode: u32,
    controller: Rc<RefCell<Controller>>,
    watched: RefCell<Option<Watched>>,
}

impl Watcher {
    fn new(mode: u32, controller: &Rc<RefCell<Controller>>) -> Rc<Self> {
        Rc::new(Self { mode, controller: controller.clone(), watched: RefCell::new(None) })
    }

    fn id(&self) -> usize {
        self.watched.borrow().as_ref().map_or(0, |watched| watched.document.addr())
    }

    /// Moves the registration to `document`, which is already watched or not at all.
    fn set(self: &Rc<Self>, document: Option<&Document>) {
        if document.map_or(0, document_id) == self.id() {
            return;
        }
        let next = document.map(|document| Watched { document, list: document.watcher_list() });
        if let Some(list) = self.watched.replace(next).and_then(|previous| previous.list.upgrade()) {
            list.remove(&**self, 0);
        }
        if let Some(document) = document {
            document.watchers.add(self.clone(), 0);
        }
    }
}

impl DocWatcher for Watcher {
    fn notify_deleted(&self, doc: &mut Document, _user_data: usize) {
        let id = document_id(doc);
        if self.id() == id {
            self.watched.take();
            self.controller.borrow_mut().document_deleted(id);
        }
    }
    fn notify_modified(&self, doc: &mut Document, mh: &DocModification, _user_data: usize) {
        if self.mode == 0 {
            self.controller.borrow_mut().document_modified(document_id(doc), mh.modification_type as u32, mh.position, mh.length);
        }
    }
    fn notify_modify_attempt(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_save_point(&self, _doc: &mut Document, _user_data: usize, _at_save_point: bool) {}
    fn notify_style_needed(&self, _doc: &mut Document, _user_data: usize, _end_pos: Position) {}
    fn notify_error_occurred(&self, _doc: &mut Document, _user_data: usize, _status: Status) {}
    fn notify_group_completed(&self, _doc: &mut Document, _user_data: usize) {}
}

/// The product's regular expressions for `Document::set_regex_search`.
///
/// `find_text` returns the position of the match, -1 when there is none, -2 for a bad
/// expression and -3 for one that is too complex (`exception_message` says why). It never
/// returns an error. `flags` may hold the `SCFIND_REGEXP_*` options beside `find_option`.
///
/// `substitute_by_position` takes the replacement syntax of Boost (`$1`, `$+{name}`, `\U`...).
/// It fails when there was no search with the document's code page yet or the document it
/// searched is gone.
pub struct RustRegexSearch {
    controller: Rc<RefCell<Controller>>,
    watchers: [Rc<Watcher>; 3],
    substituted: Vec<u8>,
}

impl Default for RustRegexSearch {
    fn default() -> Self {
        Self::new()
    }
}

impl RustRegexSearch {
    pub fn new() -> Self {
        let controller = Rc::new(RefCell::new(Controller::default()));
        let watchers = [0, 1, 2].map(|mode| Watcher::new(mode, &controller));
        Self { controller, watchers, substituted: Vec::new() }
    }
}

impl Drop for RustRegexSearch {
    fn drop(&mut self) {
        for watcher in &self.watchers {
            watcher.set(None);
        }
    }
}

impl RegexSearchBase for RustRegexSearch {
    fn find_text(
        &mut self,
        doc: &Document,
        min_pos: Position,
        max_pos: Position,
        s: &[u8],
        case_sensitive: bool,
        _word: bool,
        _word_start: bool,
        flags: i32,
        length: &mut Position,
    ) -> Result<Position, DocumentError> {
        let mut controller = self.controller.borrow_mut();
        let found = controller.find_in(doc, min_pos, max_pos, c_string(s), case_sensitive, flags as u32, length);
        EXCEPTION_MESSAGE.set(controller.error().to_bytes().to_vec());
        let documents = [0, 1, 2].map(|mode| controller.document(mode));
        drop(controller);
        for (watcher, id) in self.watchers.iter().zip(documents) {
            // The controller refers to this document, to one it referred to before this
            // search, whose watcher is in place, or to none.
            if id == document_id(doc) {
                watcher.set(Some(doc));
            } else if id == 0 {
                watcher.set(None);
            }
        }
        Ok(found)
    }

    fn substitute_by_position(&mut self, doc: &Document, text: &[u8], length: &mut Position) -> Result<&[u8], DocumentError> {
        let wide = doc.code_page() == CP_UTF8;
        let watched = self.watchers[if wide { 2 } else { 1 }].watched.borrow();
        let source = match watched.as_ref() {
            Some(watched) if std::ptr::eq(watched.document, doc) => Some(doc),
            // The captures point into another document than the one given, which happens only
            // when an engine is used directly instead of through the document that owns it.
            // SAFETY: a document is alive while its watcher list is. As for the document
            // given, the caller does not change it during this call.
            Some(watched) if watched.list.strong_count() > 0 => Some(unsafe { &*watched.document }),
            _ => None,
        };
        match self.controller.borrow_mut().substitute_in(source, wide, c_string(text)) {
            Ok(substituted) => {
                self.substituted.clear();
                self.substituted.extend_from_slice(substituted);
                *length = substituted.len() as Position;
                Ok(&self.substituted)
            }
            Err(message) => {
                EXCEPTION_MESSAGE.set(message.as_bytes().to_vec());
                Err(DocumentError::Runtime(RuntimeError(message)))
            }
        }
    }
}
