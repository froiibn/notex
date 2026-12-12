// Rust port of Scintilla's Document.h and Document.cxx: the text document that handles
// notifications, DBCS, styling, words and end of line.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original is split here by topic: this file holds the document state, the
// modification gateways (insert, delete, undo, redo), per-line data, styling and
// notifications; `navigation` holds character and word movement, `indent` the
// indentation, column and line end helpers, `fold` the fold structure queries,
// `find` searching and the built-in regular expressions, `regex` the product's regular
// expression engine, and `interface` the `IDocument`, `ILoader` and `IDocumentEditable`
// tables and `LexInterface`.
//
// Differences that follow from Rust rather than from behaviour:
// - Exceptions the original throws are returned as `DocumentError` with the same
//   partial effects (for example `undo` leaves the modification guard entered when
//   the buffer rejects a step, as the original does when the exception escapes).
// - Watchers are `Rc<dyn DocWatcher>` and receive `&mut Document`. The text of a
//   modification is copied into the notification, and only when there are watchers.
// - The original walks the watcher vector with iterators that a watcher adding or
//   removing watchers invalidates. Here the walk is by index over the watchers present
//   when it started, stopping early if the vector shrinks.
// - The watchers are in a `WatcherList` that the document owns and that a watcher's owner
//   may hold weakly, so a registration can be withdrawn without access to the document.

mod find;
mod fold;
mod handle;
mod indent;
pub mod interface;
mod navigation;
pub mod regex;
#[cfg(test)]
mod tests;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use super::case_folder::CaseFolder;
use super::cell_buffer::{CellBuffer, LineCharacterIndexType, LineEndType, PerLine};
use super::char_classify::{CharClassify, CharacterClass};
use super::character_type::{is_space_or_tab, CharacterCategoryMap};
use super::decoration::DecorationList;
use super::elapsed_period::ElapsedPeriod;
use super::per_line::{LineAnnotation, LineLevels, LineMarkers, LineState};
use super::undo_history::ActionType;
use super::{Line, Position, RuntimeError, INVALID_POSITION};

#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use find::{BuiltinRegex, RegexSearchBase};
#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use fold::HighlightDelimiter;
#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use handle::{DocumentEntry, DocumentRef, UndoGroup};
#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use indent::transform_line_ends;
pub(in crate::sci) use interface::lexer_table;
pub use interface::{IDocumentEditable, LexInterface};
#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use navigation::discard_last_combined_character;
#[allow(unused_imports, reason = "the document layer's API, not used by the product yet")]
pub use regex::RustRegexSearch;

/// `Scintilla::ModificationFlags`.
pub mod modification {
    pub const NONE: i32 = 0x0;
    pub const INSERT_TEXT: i32 = 0x1;
    pub const DELETE_TEXT: i32 = 0x2;
    pub const CHANGE_STYLE: i32 = 0x4;
    pub const CHANGE_FOLD: i32 = 0x8;
    pub const USER: i32 = 0x10;
    pub const UNDO: i32 = 0x20;
    pub const REDO: i32 = 0x40;
    pub const MULTI_STEP_UNDO_REDO: i32 = 0x80;
    pub const LAST_STEP_IN_UNDO_REDO: i32 = 0x100;
    pub const CHANGE_MARKER: i32 = 0x200;
    pub const BEFORE_INSERT: i32 = 0x400;
    pub const BEFORE_DELETE: i32 = 0x800;
    pub const MULTILINE_UNDO_REDO: i32 = 0x1000;
    pub const START_ACTION: i32 = 0x2000;
    pub const CHANGE_INDICATOR: i32 = 0x4000;
    pub const CHANGE_LINE_STATE: i32 = 0x8000;
    pub const CHANGE_MARGIN: i32 = 0x10000;
    pub const CHANGE_ANNOTATION: i32 = 0x20000;
    pub const CONTAINER: i32 = 0x40000;
    pub const LEXER_STATE: i32 = 0x80000;
    pub const INSERT_CHECK: i32 = 0x100000;
    pub const CHANGE_TAB_STOPS: i32 = 0x200000;
    pub const CHANGE_EOL_ANNOTATION: i32 = 0x400000;
    pub const EVENT_MASK_ALL: i32 = 0x7FFFFF;
}

/// `Scintilla::FindOption`.
pub mod find_option {
    pub const NONE: i32 = 0x0;
    pub const WHOLE_WORD: i32 = 0x2;
    pub const MATCH_CASE: i32 = 0x4;
    pub const WORD_START: i32 = 0x0010_0000;
    pub const REG_EXP: i32 = 0x0020_0000;
    pub const POSIX: i32 = 0x0040_0000;
    pub const CXX11_REG_EX: i32 = 0x0080_0000;
}

/// `Scintilla::DocumentOption`.
pub mod document_option {
    pub const DEFAULT: i32 = 0;
    pub const STYLES_NONE: i32 = 0x1;
    pub const TEXT_LARGE: i32 = 0x100;
}

/// `SC_CP_UTF8`.
pub const CP_UTF8: i32 = 65001;

/// `Scintilla::EndOfLine`. An application can set any number; those without a name
/// behave as `Lf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndOfLine(pub i32);

#[allow(non_upper_case_globals, reason = "the constants keep the original enumerator names")]
impl EndOfLine {
    pub const CrLf: Self = Self(0);
    pub const Cr: Self = Self(1);
    pub const Lf: Self = Self(2);
}

/// `Scintilla::Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status(pub i32);

impl Status {
    pub const OK: Self = Self(0);
    pub const FAILURE: Self = Self(1);
    pub const BAD_ALLOC: Self = Self(2);
    pub const OUTSIDE_DOCUMENT: Self = Self(3);
    pub const WARN_START: Self = Self(1000);
    pub const REG_EX: Self = Self(1001);
}

/// The exceptions the original document throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    /// `Scintilla::Failure` with its status.
    Failure(Status),
    /// A `std::runtime_error` from the buffer or undo history.
    Runtime(RuntimeError),
    /// `RegexError`: the regular expression could not be used.
    Regex,
}

impl DocumentError {
    /// What the platform layer of the original reports for an exception.
    pub fn status(self) -> Status {
        match self {
            Self::Failure(status) => status,
            Self::Runtime(_) | Self::Regex => Status::FAILURE,
        }
    }
}

impl From<RuntimeError> for DocumentError {
    fn from(error: RuntimeError) -> Self {
        Self::Runtime(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingFamily {
    EightBit,
    Unicode,
    Dbcs,
}

/// A range of text. The two values are not sorted as one end may be more significant
/// than the other, as for a selection where the end is the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

impl Range {
    pub const fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    pub const fn at(pos: Position) -> Self {
        Self { start: pos, end: pos }
    }

    pub fn valid(&self) -> bool {
        self.start != INVALID_POSITION && self.end != INVALID_POSITION
    }

    pub fn empty(&self) -> bool {
        self.start == self.end
    }

    pub fn first(&self) -> Position {
        self.start.min(self.end)
    }

    pub fn last(&self) -> Position {
        self.start.max(self.end)
    }

    /// Is the position within the range?
    pub fn contains(&self, pos: Position) -> bool {
        if self.start < self.end {
            return pos >= self.start && pos <= self.end;
        }
        pos <= self.start && pos >= self.end
    }

    /// Is the character after pos within the range?
    pub fn contains_character(&self, pos: Position) -> bool {
        if self.start < self.end {
            return pos >= self.start && pos < self.end;
        }
        pos < self.start && pos >= self.end
    }

    pub fn contains_range(&self, other: Range) -> bool {
        self.contains(other.start) && self.contains(other.end)
    }

    pub fn overlaps(&self, other: Range) -> bool {
        self.contains(other.start) || self.contains(other.end) || other.contains(self.start) || other.contains(self.end)
    }
}

/// A range of text ordered so that the start is less than or equal to the end
/// (`ForwardRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ForwardRange {
    start: Position,
    end: Position,
}

impl ForwardRange {
    pub const fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    pub const fn from_range(range: Range) -> Self {
        Self { start: range.start, end: range.end }
    }

    pub const fn to_range(self) -> Range {
        Range { start: self.start, end: self.end }
    }

    pub const fn empty(&self) -> bool {
        self.start == self.end
    }

    pub const fn first(&self) -> Position {
        self.start
    }

    pub const fn last(&self) -> Position {
        self.end
    }

    /// Is the character after pos within the range?
    pub const fn contains_character(&self, pos: Position) -> bool {
        pos >= self.start && pos < self.end
    }
}

/// Text with styles from per-line data (margins and annotations).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyledText<'a> {
    pub length: usize,
    pub text: Option<&'a [u8]>,
    pub multiple_styles: bool,
    pub style: usize,
    pub styles: Option<&'a [u8]>,
}

impl StyledText<'_> {
    fn byte(&self, index: usize) -> u8 {
        self.text.and_then(|text| text.get(index)).copied().unwrap_or(0)
    }

    /// Number of bytes from start to before '\n' or end of text.
    pub fn line_length(&self, start: usize) -> usize {
        let mut cur = start;
        while cur < self.length && self.byte(cur) != b'\n' {
            cur += 1;
        }
        cur - start
    }

    pub fn style_at(&self, i: usize) -> usize {
        if self.multiple_styles { usize::from(self.styles.and_then(|styles| styles.get(i)).copied().unwrap_or(0)) } else { self.style }
    }
}

/// View state that a document holds for its views without understanding it. A view
/// gets its own type back by upcasting to `Rc<dyn Any>` and downcasting, as the
/// original's `std::dynamic_pointer_cast` does.
pub trait ViewState: Any {
    fn truncate_undo(&self, index: i32);
}

/// Average time taken for an action such as styling, used to decide how much work
/// fits in an idle period.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActionDuration {
    duration: f64,
    min_duration: f64,
    max_duration: f64,
}

impl ActionDuration {
    pub fn new(duration: f64, min_duration: f64, max_duration: f64) -> Self {
        Self { duration, min_duration, max_duration }
    }

    pub fn add_sample(&mut self, number_actions: usize, duration_of_actions: f64) {
        // Only adjust for multiple actions to avoid instability
        const MIN_ACTIONS: usize = 8;
        if number_actions < MIN_ACTIONS {
            return;
        }
        // Alpha value for exponential smoothing.
        // Most recent value contributes 25% to smoothed value.
        const ALPHA: f64 = 0.25;
        let duration_one = duration_of_actions / number_actions as f64;
        self.duration = (ALPHA * duration_one + (1.0 - ALPHA) * self.duration).clamp(self.min_duration, self.max_duration);
    }

    pub fn duration(&self) -> f64 {
        self.duration
    }

    pub fn actions_in_allowed_time(&self, seconds_allowed: f64) -> usize {
        (seconds_allowed / self.duration()).round() as i64 as usize
    }
}

// Expect to take around 1 microsecond to style one byte of text.
// Allow for systems 10 times faster or slower.
const STYLE_ONE_BYTE_EXPECTED: f64 = 1.0 / 1_000_000.0;
const STYLE_ONE_BYTE_MINIMUM: f64 = STYLE_ONE_BYTE_EXPECTED / 10.0;
const STYLE_ONE_BYTE_MAXIMUM: f64 = STYLE_ONE_BYTE_EXPECTED * 10.0;

/// A whole character with its value and width in bytes: the code point for UTF-8,
/// lead and trail bytes jammed together for DBCS, the byte for 8-bit encodings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterExtracted {
    pub character: u32,
    pub width_bytes: u32,
}

/// The change a `DocWatcher` is told about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocModification {
    pub modification_type: i32,
    pub position: Position,
    pub length: Position,
    /// Negative if lines deleted.
    pub lines_added: Line,
    /// Only for changes to text. `None` where the original passes a null pointer.
    pub text: Option<Vec<u8>>,
    pub line: Line,
    pub fold_level_now: i32,
    pub fold_level_prev: i32,
    pub annotation_lines_added: Line,
    pub token: Position,
    /// Reasonable new caret position after undo or redo.
    pub new_pos: Position,
}

impl DocModification {
    pub fn new(modification_type: i32, position: Position, length: Position, lines_added: Line, text: Option<Vec<u8>>, line: Line, new_pos: Position) -> Self {
        Self {
            modification_type,
            position,
            length,
            lines_added,
            text,
            line,
            fold_level_now: 0,
            fold_level_prev: 0,
            annotation_lines_added: 0,
            token: 0,
            new_pos,
        }
    }

    pub fn of_type(modification_type: i32) -> Self {
        Self::new(modification_type, 0, 0, 0, None, 0, -1)
    }

    fn of_action(modification_type: i32, action: &OwnedAction) -> Self {
        Self::new(modification_type, action.position, action.len_data, 0, action.data.clone(), 0, -1)
    }
}

/// A watcher of document changes. `user_data` distinguishes several registrations of
/// the same watcher.
pub trait DocWatcher {
    fn notify_modify_attempt(&self, doc: &mut Document, user_data: usize);
    fn notify_save_point(&self, doc: &mut Document, user_data: usize, at_save_point: bool);
    fn notify_modified(&self, doc: &mut Document, mh: &DocModification, user_data: usize);
    fn notify_deleted(&self, doc: &mut Document, user_data: usize);
    fn notify_style_needed(&self, doc: &mut Document, user_data: usize, end_pos: Position);
    fn notify_error_occurred(&self, doc: &mut Document, user_data: usize, status: Status);
    fn notify_group_completed(&self, doc: &mut Document, user_data: usize);
}

/// Pairs a watcher with its user data.
#[derive(Clone)]
pub struct WatcherWithUserData {
    pub watcher: Rc<dyn DocWatcher>,
    pub user_data: usize,
}

impl WatcherWithUserData {
    fn same(&self, watcher: &dyn DocWatcher, user_data: usize) -> bool {
        std::ptr::addr_eq(Rc::as_ptr(&self.watcher), std::ptr::from_ref(watcher)) && self.user_data == user_data
    }
}

/// The watchers of a document in the order they were added. Only its document holds it
/// strongly. No borrow of the list is kept while a watcher runs or is dropped, so both may
/// change the list.
#[derive(Default)]
pub struct WatcherList(RefCell<Vec<WatcherWithUserData>>);

impl WatcherList {
    /// False when the watcher is already registered with this user data.
    pub fn add(&self, watcher: Rc<dyn DocWatcher>, user_data: usize) -> bool {
        let mut watchers = self.0.borrow_mut();
        if watchers.iter().any(|existing| existing.same(&*watcher, user_data)) {
            return false;
        }
        watchers.push(WatcherWithUserData { watcher, user_data });
        true
    }

    pub fn remove(&self, watcher: &dyn DocWatcher, user_data: usize) -> bool {
        let removed = {
            let mut watchers = self.0.borrow_mut();
            let index = watchers.iter().position(|existing| existing.same(watcher, user_data));
            index.map(|index| watchers.remove(index))
        };
        removed.is_some()
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    fn get(&self, index: usize) -> Option<WatcherWithUserData> {
        self.0.borrow().get(index).cloned()
    }
}

/// An undo step copied out of the history so the document can be changed and
/// watchers notified while it is in use.
struct OwnedAction {
    at: ActionType,
    position: Position,
    len_data: Position,
    data: Option<Vec<u8>>,
}

/// The document's per-line data. The original document is itself the `PerLine` of its
/// buffer and forwards to these six; here they live in the buffer's slot.
pub(crate) struct DocumentPerLine {
    pub(crate) markers: LineMarkers,
    pub(crate) levels: LineLevels,
    pub(crate) state: LineState,
    pub(crate) margin: LineAnnotation,
    pub(crate) annotation: LineAnnotation,
    pub(crate) eol_annotation: LineAnnotation,
}

impl DocumentPerLine {
    fn new() -> Self {
        Self {
            markers: LineMarkers::new(),
            levels: LineLevels::new(),
            state: LineState::new(),
            margin: LineAnnotation::new(),
            annotation: LineAnnotation::new(),
            eol_annotation: LineAnnotation::new(),
        }
    }

    fn each(&mut self, mut f: impl FnMut(&mut dyn PerLine)) {
        f(&mut self.markers);
        f(&mut self.levels);
        f(&mut self.state);
        f(&mut self.margin);
        f(&mut self.annotation);
        f(&mut self.eol_annotation);
    }
}

impl PerLine for DocumentPerLine {
    fn init(&mut self) {
        self.each(|pl| pl.init());
    }
    fn insert_line(&mut self, line: Line) {
        self.each(|pl| pl.insert_line(line));
    }
    fn insert_lines(&mut self, line: Line, lines: Line) {
        self.each(|pl| pl.insert_lines(line, lines));
    }
    fn remove_line(&mut self, line: Line) {
        self.each(|pl| pl.remove_line(line));
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }
}

/// The document. Its address is handed to lexers and loaders as `IDocument`,
/// `ILoader` and `IDocumentEditable`, so it lives in a `Box` and must not move while
/// those pointers are in use.
#[repr(C)]
pub struct Document {
    // The three interface tables come first; `interface` finds the document from them.
    idocument: crate::lexlib::document::IDocument,
    iloader: interface::ILoader,
    ieditable: interface::IDocumentEditable,
    ref_count: Cell<i32>,
    /// Where the views find the document now; see `handle`.
    access: Rc<handle::DocumentAccess>,
    cb: CellBuffer,
    char_class: CharClassify,
    char_map: CharacterCategoryMap,
    pcf: Option<Box<dyn CaseFolder>>,
    end_styled: Position,
    style_clock: i32,
    entered_modification: i32,
    entered_styling: i32,
    entered_read_only_count: i32,
    insertion_set: bool,
    insertion: Vec<u8>,
    watchers: Rc<WatcherList>,
    regex: Option<Box<dyn RegexSearchBase>>,
    pli: Option<Box<LexInterface>>,
    view_data: BTreeMap<usize, Rc<dyn ViewState>>,

    pub eol_mode: EndOfLine,
    /// Can also be `CP_UTF8` to enable UTF-8 mode.
    pub dbcs_code_page: i32,
    pub line_end_bit_set: LineEndType,
    pub tab_in_chars: i32,
    pub indent_in_chars: i32,
    pub actual_indent_in_chars: i32,
    pub use_tabs: bool,
    pub tab_indents: bool,
    pub backspace_unindents: bool,
    pub duration_style_one_byte: ActionDuration,
    pub decorations: DecorationList,
}

/// `Document::standardTabSize`.
pub const STANDARD_TAB_SIZE: i32 = 8;

impl Drop for Document {
    fn drop(&mut self) {
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_deleted(doc, watcher.user_data));
    }
}

impl Document {
    /// A document with `options` (`document_option`). Boxed as its address is
    /// handed out through its interfaces.
    pub fn new(options: i32) -> Box<Self> {
        let mut cb = CellBuffer::new(options & document_option::STYLES_NONE == 0, options & document_option::TEXT_LARGE != 0);
        cb.set_per_line(Some(Box::new(DocumentPerLine::new())));
        let mut doc = Box::new(Self {
            idocument: crate::lexlib::document::IDocument { vtbl: &interface::IDOCUMENT_VTBL },
            iloader: interface::ILoader { vtbl: &interface::ILOADER_VTBL },
            ieditable: interface::IDocumentEditable { vtbl: &interface::IDOCUMENT_EDITABLE_VTBL },
            ref_count: Cell::new(0),
            access: Self::new_access(),
            cb,
            char_class: CharClassify::new(),
            char_map: CharacterCategoryMap::default(),
            pcf: None,
            end_styled: 0,
            style_clock: 0,
            entered_modification: 0,
            entered_styling: 0,
            entered_read_only_count: 0,
            insertion_set: false,
            insertion: Vec::new(),
            watchers: Rc::default(),
            regex: None,
            pli: None,
            view_data: BTreeMap::new(),
            eol_mode: EndOfLine::CrLf,
            dbcs_code_page: CP_UTF8,
            line_end_bit_set: LineEndType::Default,
            tab_in_chars: STANDARD_TAB_SIZE,
            indent_in_chars: 0,
            actual_indent_in_chars: STANDARD_TAB_SIZE,
            use_tabs: true,
            tab_indents: true,
            backspace_unindents: false,
            duration_style_one_byte: ActionDuration::new(STYLE_ONE_BYTE_EXPECTED, STYLE_ONE_BYTE_MINIMUM, STYLE_ONE_BYTE_MAXIMUM),
            decorations: DecorationList::new(),
        });
        let utf8 = CP_UTF8 == doc.dbcs_code_page;
        doc.cb.set_utf8_substance(utf8);
        doc
    }

    // Per-line data

    pub(crate) fn per_line(&self) -> &DocumentPerLine {
        self.cb.per_line().and_then(PerLine::as_any).and_then(|any| any.downcast_ref()).expect("document per-line data")
    }

    pub(crate) fn per_line_mut(&mut self) -> &mut DocumentPerLine {
        self.cb.per_line_mut().and_then(PerLine::as_any_mut).and_then(|any| any.downcast_mut()).expect("document per-line data")
    }

    pub fn line_end_types_supported(&self) -> LineEndType {
        if CP_UTF8 == self.dbcs_code_page
            && let Some(pli) = &self.pli
        {
            return pli.line_end_types_supported();
        }
        LineEndType::Default
    }

    fn line_end_types_active(&self, allowed: LineEndType) -> LineEndType {
        if allowed.0 & self.line_end_types_supported().0 & LineEndType::Unicode.0 != 0 {
            LineEndType::Unicode
        } else {
            LineEndType::Default
        }
    }

    pub fn set_dbcs_code_page(&mut self, dbcs_code_page: i32) -> bool {
        if self.dbcs_code_page != dbcs_code_page {
            self.dbcs_code_page = dbcs_code_page;
            self.set_case_folder(None);
            let active = self.line_end_types_active(self.line_end_bit_set);
            self.cb.set_line_end_types(active);
            self.cb.set_utf8_substance(CP_UTF8 == self.dbcs_code_page);
            self.modified_at(0); // Need to restyle whole document
            return true;
        }
        false
    }

    pub fn get_line_end_types_allowed(&self) -> LineEndType {
        self.cb.get_line_end_types()
    }

    pub fn set_line_end_types_allowed(&mut self, line_end_bit_set: LineEndType) -> bool {
        if self.line_end_bit_set != line_end_bit_set {
            self.line_end_bit_set = line_end_bit_set;
            let active = self.line_end_types_active(line_end_bit_set);
            if active != self.cb.get_line_end_types() {
                self.modified_at(0);
                self.cb.set_line_end_types(active);
                return true;
            }
        }
        false
    }

    pub fn get_line_end_types_active(&self) -> LineEndType {
        self.cb.get_line_end_types()
    }

    // Reference counting

    /// Increase reference count and return its previous value.
    pub fn add_ref(&self) -> i32 {
        self.ref_count.replace(self.ref_count.get() + 1)
    }

    /// Decrease the reference count and return the new value, freeing the document
    /// when it reaches zero.
    ///
    /// # Safety
    /// `this` must come from `Box::into_raw` of a `Document::new` result and must not
    /// be used after the count reaches zero.
    pub unsafe fn release(this: *mut Self) -> i32 {
        let current = unsafe {
            (*this).ref_count.set((*this).ref_count.get() - 1);
            (*this).ref_count.get()
        };
        if current == 0 {
            drop(unsafe { Box::from_raw(this) });
        }
        current
    }

    pub fn ref_count(&self) -> i32 {
        self.ref_count.get()
    }

    pub fn version(&self) -> i32 {
        interface::DV_RELEASE4
    }

    pub fn de_version(&self) -> i32 {
        interface::DE_RELEASE0
    }

    /// Tell the watchers an error has occurred.
    pub fn set_error_status(&mut self, status: i32) {
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_error_occurred(doc, watcher.user_data, Status(status)));
    }

    pub fn check_position(&self, pos: Position) -> Result<(), DocumentError> {
        if pos < 0 || pos > self.length() {
            return Err(DocumentError::Failure(Status::OUTSIDE_DOCUMENT));
        }
        Ok(())
    }

    // Undo state

    pub fn set_save_point(&mut self) {
        self.cb.set_save_point();
        self.notify_save_point(true);
    }

    pub fn tentative_undo(&mut self) -> Result<(), DocumentError> {
        if !self.tentative_active() {
            return Ok(());
        }
        self.check_read_only();
        if self.entered_modification == 0 {
            self.entered_modification += 1;
            if !self.cb.is_read_only() {
                let start_save_point = self.cb.is_save_point();
                let mut multi_line = false;
                let steps = self.cb.tentative_steps();
                for step in 0..steps {
                    let prev_lines_total = self.lines_total();
                    let action = self.undo_step();
                    if action.at == ActionType::REMOVE {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_INSERT | modification::UNDO, &action));
                    } else if action.at == ActionType::CONTAINER {
                        let mut dm = DocModification::of_type(modification::CONTAINER | modification::UNDO);
                        dm.token = action.position;
                        self.notify_modified(dm);
                    } else {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_DELETE | modification::UNDO, &action));
                    }
                    self.cb.perform_undo_step()?;
                    if action.at != ActionType::CONTAINER {
                        self.modified_at(action.position);
                    }

                    let mut mod_flags = modification::UNDO;
                    // With undo, an insertion action becomes a deletion notification
                    if action.at == ActionType::REMOVE {
                        mod_flags |= modification::INSERT_TEXT;
                    } else if action.at == ActionType::INSERT {
                        mod_flags |= modification::DELETE_TEXT;
                    }
                    if steps > 1 {
                        mod_flags |= modification::MULTI_STEP_UNDO_REDO;
                    }
                    let lines_added = self.lines_total() - prev_lines_total;
                    if lines_added != 0 {
                        multi_line = true;
                    }
                    if step == steps - 1 {
                        mod_flags |= modification::LAST_STEP_IN_UNDO_REDO;
                        if multi_line {
                            mod_flags |= modification::MULTILINE_UNDO_REDO;
                        }
                    }
                    self.notify_modified(DocModification::new(mod_flags, action.position, action.len_data, lines_added, action.data, 0, -1));
                }

                let end_save_point = self.cb.is_save_point();
                if start_save_point != end_save_point {
                    self.notify_save_point(end_save_point);
                }

                self.cb.tentative_commit();
            }
            self.entered_modification -= 1;
        }
        Ok(())
    }

    fn copy_action(&self, action: super::undo_history::Action<'_>) -> OwnedAction {
        let data = (!self.watchers.is_empty() && !action.data.is_empty()).then(|| action.data.to_vec());
        OwnedAction { at: action.at, position: action.position, len_data: action.len_data, data }
    }

    fn undo_step(&self) -> OwnedAction {
        self.copy_action(self.cb.get_undo_step())
    }

    fn redo_step(&self) -> OwnedAction {
        self.copy_action(self.cb.get_redo_step())
    }

    pub fn undo_actions(&self) -> i32 {
        self.cb.undo_actions()
    }
    pub fn set_undo_save_point(&mut self, action: i32) {
        self.cb.set_undo_save_point(action);
    }
    pub fn undo_save_point(&self) -> i32 {
        self.cb.undo_save_point()
    }
    pub fn set_undo_detach(&mut self, action: i32) {
        self.cb.set_undo_detach(action);
    }
    pub fn undo_detach(&self) -> i32 {
        self.cb.undo_detach()
    }
    pub fn set_undo_tentative(&mut self, action: i32) {
        self.cb.set_undo_tentative(action);
    }
    pub fn undo_tentative(&self) -> i32 {
        self.cb.undo_tentative()
    }
    pub fn set_undo_current(&mut self, action: i32) -> Result<(), DocumentError> {
        Ok(self.cb.set_undo_current(action)?)
    }
    pub fn undo_current(&self) -> i32 {
        self.cb.undo_current()
    }
    pub fn undo_action_type(&self, action: i32) -> i32 {
        self.cb.undo_action_type(action)
    }
    pub fn undo_action_position(&self, action: i32) -> Position {
        self.cb.undo_action_position(action)
    }
    pub fn undo_action_text(&self, action: i32) -> &[u8] {
        self.cb.undo_action_text(action)
    }
    pub fn push_undo_action_type(&mut self, action_type: i32, position: Position) {
        self.cb.push_undo_action_type(action_type, position);
    }
    pub fn change_last_undo_action_text(&mut self, text: &[u8]) {
        self.cb.change_last_undo_action_text(text);
    }
    pub fn change_history_set(&mut self, set: bool) {
        self.cb.change_history_set(set);
    }
    pub fn edition_at(&self, pos: Position) -> i32 {
        self.cb.edition_at(pos)
    }
    pub fn edition_end_run(&self, pos: Position) -> Position {
        self.cb.edition_end_run(pos)
    }
    pub fn edition_deletes_at(&self, pos: Position) -> u32 {
        self.cb.edition_deletes_at(pos)
    }
    pub fn edition_next_delete(&self, pos: Position) -> Position {
        self.cb.edition_next_delete(pos)
    }

    pub fn can_undo(&self) -> bool {
        self.cb.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.cb.can_redo()
    }
    pub fn delete_undo_history(&mut self) {
        self.cb.delete_undo_history();
    }
    pub fn set_undo_collection(&mut self, collect_undo: bool) -> bool {
        self.cb.set_undo_collection(collect_undo)
    }
    pub fn is_collecting_undo(&self) -> bool {
        self.cb.is_collecting_undo()
    }
    pub fn begin_undo_action(&mut self, coalesce_with_prior: bool) {
        self.cb.begin_undo_action(coalesce_with_prior);
    }

    pub fn end_undo_action(&mut self) {
        self.cb.end_undo_action();
        if self.undo_sequence_depth() == 0 {
            // Broadcast notification to views to allow end of group processing.
            self.notify_group_completed();
        }
    }

    pub fn undo_sequence_depth(&self) -> i32 {
        self.cb.undo_sequence_depth()
    }
    pub fn after_undo_sequence_start(&self) -> bool {
        self.cb.after_undo_sequence_start()
    }
    pub fn add_undo_action(&mut self, token: Position, may_coalesce: bool) {
        self.cb.add_undo_action(token, may_coalesce);
    }
    pub fn is_save_point(&self) -> bool {
        self.cb.is_save_point()
    }
    pub fn tentative_start(&mut self) {
        self.cb.tentative_start();
    }
    pub fn tentative_commit(&mut self) {
        self.cb.tentative_commit();
    }
    pub fn tentative_active(&self) -> bool {
        self.cb.tentative_active()
    }

    /// `UndoGroup`: runs `f` inside an undo group when `group_needed`, ending the
    /// group however `f` returns.
    pub fn undo_group<R>(&mut self, group_needed: bool, f: impl FnOnce(&mut Self) -> R) -> R {
        if group_needed {
            self.begin_undo_action(false);
        }
        let result = f(self);
        if group_needed {
            self.end_undo_action();
        }
        result
    }

    // Text access

    pub fn buffer_pointer(&mut self) -> &[u8] {
        self.cb.buffer_pointer()
    }
    pub fn range_pointer(&mut self, position: Position, range_length: Position) -> &[u8] {
        self.cb.range_pointer(position, range_length)
    }
    pub fn gap_position(&self) -> Position {
        self.cb.gap_position()
    }
    pub fn char_at(&self, position: Position) -> u8 {
        self.cb.char_at(position)
    }
    pub fn get_char_range(&self, buffer: &mut [u8], position: Position) {
        self.cb.get_char_range(buffer, position);
    }
    pub fn style_at(&self, position: Position) -> u8 {
        self.cb.style_at(position)
    }
    pub fn style_index_at(&self, position: Position) -> i32 {
        i32::from(self.cb.style_at(position))
    }
    pub fn get_style_range(&self, buffer: &mut [u8], position: Position) {
        self.cb.get_style_range(buffer, position);
    }
    pub fn length(&self) -> Position {
        self.cb.length()
    }
    pub fn allocate(&mut self, new_size: Position) -> Result<(), DocumentError> {
        Ok(self.cb.allocate(new_size)?)
    }
    pub fn contains_line_end(&self, s: &[u8]) -> bool {
        self.cb.contains_line_end(s)
    }
    pub fn set_read_only(&mut self, set: bool) {
        self.cb.set_read_only(set);
    }
    pub fn is_read_only(&self) -> bool {
        self.cb.is_read_only()
    }
    pub fn is_large(&self) -> bool {
        self.cb.is_large()
    }
    pub fn options(&self) -> i32 {
        (if self.is_large() { document_option::TEXT_LARGE } else { document_option::DEFAULT })
            | (if self.cb.has_styles() { document_option::DEFAULT } else { document_option::STYLES_NONE })
    }

    // Markers

    pub fn get_mark(&self, line: Line, include_change_history: bool) -> i32 {
        let mut marks_history = 0;
        if include_change_history && line < self.lines_total() {
            let mut marks_edition: i32 = 0;
            let start = self.line_start(line);
            let line_next = self.line_start(line + 1);
            let mut position = start;
            while position < line_next {
                let edition = self.edition_at(position);
                if edition != 0 {
                    marks_edition |= 1 << (edition - 1);
                }
                position = self.edition_end_run(position);
            }
            let line_end = self.line_end(line);
            let mut position = start;
            while position <= line_end {
                marks_edition |= self.edition_deletes_at(position) as i32;
                position = self.edition_next_delete(position);
            }
            // Bits: RevertedToOrigin, Saved, Modified, RevertedToModified
            const EDITION_SHIFT: u32 = 21; // MarkerOutline::HistoryRevertedToOrigin
            marks_history = ((marks_edition as u32) << EDITION_SHIFT) as i32;
        }
        marks_history | self.per_line().markers.mark_value(line)
    }

    pub fn marker_next(&self, line_start: Line, mask: i32) -> Line {
        self.per_line().markers.marker_next(line_start, mask)
    }

    pub fn add_mark(&mut self, line: Line, marker_num: i32) -> i32 {
        if line >= 0 && line < self.lines_total() {
            let lines = self.lines_total();
            let prev = self.per_line_mut().markers.add_mark(line, marker_num, lines);
            let mh = DocModification::new(modification::CHANGE_MARKER, self.line_start(line), 0, 0, None, line, -1);
            self.notify_modified(mh);
            return prev;
        }
        -1
    }

    pub fn add_mark_set(&mut self, line: Line, value_set: i32) {
        if line < 0 || line >= self.lines_total() {
            return;
        }
        let mut m = value_set as u32;
        let mut i = 0;
        while m != 0 {
            if m & 1 != 0 {
                let lines = self.lines_total();
                self.per_line_mut().markers.add_mark(line, i, lines);
            }
            i += 1;
            m >>= 1;
        }
        let mh = DocModification::new(modification::CHANGE_MARKER, self.line_start(line), 0, 0, None, line, -1);
        self.notify_modified(mh);
    }

    pub fn delete_mark(&mut self, line: Line, marker_num: i32) {
        self.per_line_mut().markers.delete_mark(line, marker_num, false);
        let mh = DocModification::new(modification::CHANGE_MARKER, self.line_start(line), 0, 0, None, line, -1);
        self.notify_modified(mh);
    }

    pub fn delete_mark_from_handle(&mut self, marker_handle: i32) {
        self.per_line_mut().markers.delete_mark_from_handle(marker_handle);
        let mut mh = DocModification::of_type(modification::CHANGE_MARKER);
        mh.line = -1;
        self.notify_modified(mh);
    }

    pub fn delete_all_marks(&mut self, marker_num: i32) {
        let mut some_changes = false;
        let mut line = 0;
        while line < self.lines_total() {
            if self.per_line_mut().markers.delete_mark(line, marker_num, true) {
                some_changes = true;
            }
            line += 1;
        }
        if some_changes {
            let mut mh = DocModification::of_type(modification::CHANGE_MARKER);
            mh.line = -1;
            self.notify_modified(mh);
        }
    }

    pub fn line_from_handle(&self, marker_handle: i32) -> Line {
        self.per_line().markers.line_from_handle(marker_handle)
    }

    pub fn marker_number_from_line(&self, line: Line, which: i32) -> i32 {
        self.per_line().markers.number_from_line(line, which)
    }

    pub fn marker_handle_from_line(&self, line: Line, which: i32) -> i32 {
        self.per_line().markers.handle_from_line(line, which)
    }

    // Lines

    pub fn line_start(&self, line: Line) -> Position {
        self.cb.line_start(line)
    }

    pub fn line_length(&self, line: Line) -> Position {
        self.cb.line_start(line + 1) - self.cb.line_start(line)
    }

    pub fn is_line_start_position(&self, position: Position) -> bool {
        self.line_start_position(position) == position
    }

    pub fn line_end(&self, line: Line) -> Position {
        self.cb.line_end(line)
    }

    pub fn line_from_position(&self, pos: Position) -> Line {
        self.cb.line_from_position(pos)
    }

    pub fn sci_line_from_position(&self, pos: Position) -> Line {
        self.cb.line_from_position(pos)
    }

    pub fn line_start_position(&self, position: Position) -> Position {
        self.cb.line_start(self.cb.line_from_position(position))
    }

    pub fn line_end_position(&self, position: Position) -> Position {
        self.cb.line_end(self.cb.line_from_position(position))
    }

    pub fn is_line_end_position(&self, position: Position) -> bool {
        self.line_end_position(position) == position
    }

    pub fn is_position_in_line_end(&self, position: Position) -> bool {
        position >= self.line_end_position(position)
    }

    pub fn vc_home_position(&self, position: Position) -> Position {
        let line = self.sci_line_from_position(position);
        let start_position = self.line_start(line);
        let end_line = self.line_end(line);
        let mut start_text = start_position;
        while start_text < end_line && is_space_or_tab(i32::from(self.cb.char_at(start_text) as i8)) {
            start_text += 1;
        }
        if position == start_text {
            return start_position;
        }
        start_text
    }

    pub fn index_line_start(&self, line: Line, line_character_index: LineCharacterIndexType) -> Position {
        self.cb.index_line_start(line, line_character_index)
    }

    pub fn line_from_position_index(&self, pos: Position, line_character_index: LineCharacterIndexType) -> Line {
        self.cb.line_from_position_index(pos, line_character_index)
    }

    pub fn line_from_position_after(&self, line: Line, length: Position) -> Line {
        let pos_after = self.cb.line_start(line) + length;
        if pos_after >= self.length() {
            return self.lines_total();
        }
        let line_after = self.sci_line_from_position(pos_after);
        if line_after > line {
            return line_after;
        }
        // Want to make some progress so return next line
        line_after + 1
    }

    pub fn line_character_index(&self) -> LineCharacterIndexType {
        self.cb.line_character_index()
    }
    pub fn allocate_line_character_index(&mut self, line_character_index: LineCharacterIndexType) {
        self.cb.allocate_line_character_index(line_character_index);
    }
    pub fn release_line_character_index(&mut self, line_character_index: LineCharacterIndexType) {
        self.cb.release_line_character_index(line_character_index);
    }
    pub fn lines_total(&self) -> Line {
        self.cb.lines()
    }
    pub fn allocate_lines(&mut self, lines: Line) {
        self.cb.allocate_lines(lines);
    }

    // Fold levels

    pub fn set_level(&mut self, line: Line, level: i32) -> i32 {
        let lines = self.lines_total();
        let prev = self.per_line_mut().levels.set_level(line, level, lines);
        if prev != level {
            let mut mh =
                DocModification::new(modification::CHANGE_FOLD | modification::CHANGE_MARKER, self.line_start(line), 0, 0, None, line, -1);
            mh.fold_level_now = level;
            mh.fold_level_prev = prev;
            self.notify_modified(mh);
        }
        prev
    }

    pub fn get_level(&self, line: Line) -> i32 {
        self.per_line().levels.level(line)
    }

    pub fn get_fold_level(&self, line: Line) -> i32 {
        self.per_line().levels.fold_level(line)
    }

    pub fn clear_levels(&mut self) {
        self.per_line_mut().levels.clear_levels();
    }

    pub fn get_fold_parent(&self, line: Line) -> Line {
        self.per_line().levels.fold_parent(line)
    }

    // Character classes

    pub fn set_default_char_classes(&mut self, include_word_class: bool) {
        self.char_class.set_default_char_classes(include_word_class);
    }
    pub fn set_char_classes(&mut self, chars: &[u8], new_char_class: CharacterClass) {
        self.char_class.set_char_classes(chars, new_char_class);
    }
    /// The characters of a class, highest first, as `GetCharsOfClass` writes them.
    pub fn get_chars_of_class(&self, character_class: CharacterClass) -> Vec<u8> {
        self.char_class.chars_of_class(character_class)
    }
    pub fn set_character_category_optimization(&mut self, count_characters: i32) {
        self.char_map.optimize(count_characters);
    }
    pub fn character_category_optimization(&self) -> i32 {
        self.char_map.size()
    }
    pub(crate) fn char_classify(&self) -> &CharClassify {
        &self.char_class
    }

    pub fn has_case_folder(&self) -> bool {
        self.pcf.is_some()
    }

    pub fn set_case_folder(&mut self, pcf: Option<Box<dyn CaseFolder>>) {
        self.pcf = pcf;
    }

    // Modification

    pub fn modified_at(&mut self, pos: Position) {
        if self.end_styled > pos {
            self.end_styled = pos;
        }
    }

    pub fn check_read_only(&mut self) {
        if self.cb.is_read_only() && self.entered_read_only_count == 0 {
            self.entered_read_only_count += 1;
            self.notify_modify_attempt();
            self.entered_read_only_count -= 1;
        }
    }

    /// `TrimReplacement`: shrink `text` and `range` by the bytes they share at each end.
    pub fn trim_replacement<'t>(&self, mut text: &'t [u8], range: &mut Range) -> &'t [u8] {
        while let Some((&front, rest)) = text.split_first() {
            if range.empty() || front != self.char_at(range.start) {
                break;
            }
            text = rest;
            range.start += 1;
        }
        while let Some((&back, rest)) = text.split_last() {
            if range.empty() || back != self.char_at(range.end - 1) {
                break;
            }
            text = rest;
            range.end -= 1;
        }
        text
    }

    fn modification_text(&self, text: &[u8]) -> Option<Vec<u8>> {
        (!self.watchers.is_empty()).then(|| text.to_vec())
    }

    // Document only modified by gateways delete_chars, insert_string, undo, redo,
    // and set_style_at. set_style_at does not change the persistent state of a document.

    pub fn delete_chars(&mut self, pos: Position, len: Position) -> bool {
        if pos < 0 || len <= 0 || pos + len > self.length() {
            return false;
        }
        self.check_read_only();
        if self.entered_modification != 0 {
            return false;
        }
        self.entered_modification += 1;
        if !self.cb.is_read_only() {
            if self.cb.is_collecting_undo() && self.cb.can_redo() {
                // Abandoning some undo actions so truncate any later selections
                self.truncate_undo_comments(self.cb.undo_current());
            }
            self.notify_modified(DocModification::new(modification::BEFORE_DELETE | modification::USER, pos, len, 0, None, 0, -1));
            let prev_lines_total = self.lines_total();
            let start_save_point = self.cb.is_save_point();
            let mut start_sequence = false;
            let watching = !self.watchers.is_empty();
            let text = self.cb.delete_chars(pos, len, &mut start_sequence).map(|text| if watching { text.to_vec() } else { Vec::new() });
            if start_save_point && self.cb.is_collecting_undo() {
                self.notify_save_point(false);
            }
            if pos < self.length() || pos == 0 {
                self.modified_at(pos);
            } else {
                let previous = self.next_position(pos, -1);
                self.modified_at(previous);
            }
            let lines_added = self.lines_total() - prev_lines_total;
            self.notify_modified(DocModification::new(
                modification::DELETE_TEXT | modification::USER | if start_sequence { modification::START_ACTION } else { modification::NONE },
                pos,
                len,
                lines_added,
                text,
                0,
                -1,
            ));
        }
        self.entered_modification -= 1;
        !self.cb.is_read_only()
    }

    /// Insert a string. Returns the length inserted, which a watcher may change
    /// through `change_insertion`.
    pub fn insert_string(&mut self, position: Position, s: &[u8]) -> Result<Position, DocumentError> {
        if s.is_empty() {
            return Ok(0);
        }
        self.check_position(position)?;
        self.check_read_only(); // Application may change read only state here
        if self.cb.is_read_only() {
            return Ok(0);
        }
        if self.entered_modification != 0 {
            return Ok(0);
        }
        self.entered_modification += 1;
        self.insertion_set = false;
        self.insertion.clear();
        let insert_length = s.len() as Position;
        self.notify_modified(DocModification::new(modification::INSERT_CHECK, position, insert_length, 0, self.modification_text(s), 0, -1));
        let replacement;
        let s = if self.insertion_set {
            if self.insertion.is_empty() {
                self.entered_modification -= 1;
                return Ok(0);
            }
            replacement = std::mem::take(&mut self.insertion);
            &replacement[..]
        } else {
            s
        };
        let insert_length = s.len() as Position;
        if self.cb.is_collecting_undo() && self.cb.can_redo() {
            // Abandoning some undo actions so truncate any later selections
            self.truncate_undo_comments(self.cb.undo_current());
        }
        self.notify_modified(DocModification::new(modification::BEFORE_INSERT | modification::USER, position, insert_length, 0, self.modification_text(s), 0, -1));
        let prev_lines_total = self.lines_total();
        let start_save_point = self.cb.is_save_point();
        let mut start_sequence = false;
        let watching = !self.watchers.is_empty();
        let text = self.cb.insert_string(position, s, &mut start_sequence);
        let text = watching.then(|| text.to_vec());
        if start_save_point && self.cb.is_collecting_undo() {
            self.notify_save_point(false);
        }
        self.modified_at(position);
        let lines_added = self.lines_total() - prev_lines_total;
        self.notify_modified(DocModification::new(
            modification::INSERT_TEXT | modification::USER | if start_sequence { modification::START_ACTION } else { modification::NONE },
            position,
            insert_length,
            lines_added,
            text,
            0,
            -1,
        ));
        if self.insertion_set {
            // Free memory as could be large
            self.insertion = Vec::new();
        }
        self.entered_modification -= 1;
        Ok(insert_length)
    }

    /// Called by a watcher during the `INSERT_CHECK` notification to replace the text
    /// being inserted.
    pub fn change_insertion(&mut self, s: &[u8]) {
        self.insertion_set = true;
        self.insertion.clear();
        self.insertion.extend_from_slice(s);
    }

    /// `ILoader::AddData`.
    pub fn add_data(&mut self, data: &[u8]) -> i32 {
        let position = self.length();
        match self.insert_string(position, data) {
            Ok(_) => Status::OK.0,
            Err(_) => Status::FAILURE.0,
        }
    }

    pub fn undo(&mut self) -> Result<Position, DocumentError> {
        let mut new_pos = -1;
        self.check_read_only();
        if self.entered_modification == 0 && self.cb.is_collecting_undo() {
            self.entered_modification += 1;
            if !self.cb.is_read_only() {
                let start_save_point = self.cb.is_save_point();
                let mut multi_line = false;
                let steps = self.cb.start_undo();
                let mut coalesced_remove = Range::at(0); // Default is empty at 0
                for step in 0..steps {
                    let prev_lines_total = self.lines_total();
                    let action = self.undo_step();
                    if action.at == ActionType::REMOVE {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_INSERT | modification::UNDO, &action));
                    } else if action.at == ActionType::CONTAINER {
                        let mut dm = DocModification::of_type(modification::CONTAINER | modification::UNDO);
                        dm.token = action.position;
                        self.notify_modified(dm);
                    } else {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_DELETE | modification::UNDO, &action));
                    }
                    self.cb.perform_undo_step()?;
                    if action.at != ActionType::CONTAINER {
                        if action.at == ActionType::INSERT && action.position >= self.length() && action.position > 0 {
                            let previous = self.next_position(action.position, -1);
                            self.modified_at(previous);
                        } else {
                            self.modified_at(action.position);
                        }
                        new_pos = action.position;
                    }

                    let mut mod_flags = modification::UNDO;
                    // With undo, an insertion action becomes a deletion notification
                    if action.at == ActionType::REMOVE {
                        new_pos += action.len_data;
                        mod_flags |= modification::INSERT_TEXT;
                        if coalesced_remove.contains(action.position) {
                            coalesced_remove.end += action.len_data;
                            new_pos = coalesced_remove.end;
                        } else {
                            coalesced_remove = Range::new(action.position, action.position + action.len_data);
                        }
                    } else if action.at == ActionType::INSERT {
                        mod_flags |= modification::DELETE_TEXT;
                        coalesced_remove = Range::at(0);
                    }
                    if steps > 1 {
                        mod_flags |= modification::MULTI_STEP_UNDO_REDO;
                    }
                    let lines_added = self.lines_total() - prev_lines_total;
                    if lines_added != 0 {
                        multi_line = true;
                    }
                    if step == steps - 1 {
                        mod_flags |= modification::LAST_STEP_IN_UNDO_REDO;
                        if multi_line {
                            mod_flags |= modification::MULTILINE_UNDO_REDO;
                        }
                    }
                    self.notify_modified(DocModification::new(mod_flags, action.position, action.len_data, lines_added, action.data, 0, new_pos));
                }

                let end_save_point = self.cb.is_save_point();
                if start_save_point != end_save_point {
                    self.notify_save_point(end_save_point);
                }
            }
            self.entered_modification -= 1;
        }
        Ok(new_pos)
    }

    pub fn redo(&mut self) -> Position {
        let mut new_pos = -1;
        self.check_read_only();
        if self.entered_modification == 0 && self.cb.is_collecting_undo() {
            self.entered_modification += 1;
            if !self.cb.is_read_only() {
                let start_save_point = self.cb.is_save_point();
                let mut multi_line = false;
                let steps = self.cb.start_redo();
                for step in 0..steps {
                    let prev_lines_total = self.lines_total();
                    let action = self.redo_step();
                    if action.at == ActionType::INSERT {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_INSERT | modification::REDO, &action));
                    } else if action.at == ActionType::CONTAINER {
                        let mut dm = DocModification::of_type(modification::CONTAINER | modification::REDO);
                        dm.token = action.position;
                        self.notify_modified(dm);
                    } else {
                        self.notify_modified(DocModification::of_action(modification::BEFORE_DELETE | modification::REDO, &action));
                    }
                    self.cb.perform_redo_step();
                    if action.at != ActionType::CONTAINER {
                        self.modified_at(action.position);
                        new_pos = action.position;
                    }

                    let mut mod_flags = modification::REDO;
                    if action.at == ActionType::INSERT {
                        new_pos += action.len_data;
                        mod_flags |= modification::INSERT_TEXT;
                    } else if action.at == ActionType::REMOVE {
                        mod_flags |= modification::DELETE_TEXT;
                    }
                    if steps > 1 {
                        mod_flags |= modification::MULTI_STEP_UNDO_REDO;
                    }
                    let lines_added = self.lines_total() - prev_lines_total;
                    if lines_added != 0 {
                        multi_line = true;
                    }
                    if step == steps - 1 {
                        mod_flags |= modification::LAST_STEP_IN_UNDO_REDO;
                        if multi_line {
                            mod_flags |= modification::MULTILINE_UNDO_REDO;
                        }
                    }
                    self.notify_modified(DocModification::new(mod_flags, action.position, action.len_data, lines_added, action.data, 0, new_pos));
                }

                let end_save_point = self.cb.is_save_point();
                if start_save_point != end_save_point {
                    self.notify_save_point(end_save_point);
                }
            }
            self.entered_modification -= 1;
        }
        new_pos
    }

    // Styling

    pub fn start_styling(&mut self, position: Position) {
        self.end_styled = position;
    }

    pub fn set_style_for(&mut self, length: Position, style: u8) -> bool {
        if self.entered_styling != 0 {
            return false;
        }
        self.entered_styling += 1;
        let cr = self.cb.set_style_for(self.end_styled, length, style);
        if !cr.is_empty() {
            let mh = DocModification::new(modification::CHANGE_STYLE | modification::USER, cr.start, cr.end - cr.start + 1, 0, None, 0, -1);
            self.notify_modified(mh);
        }
        self.end_styled += length;
        self.entered_styling -= 1;
        true
    }

    /// `SetStyles` for `length` bytes of `styles`. A `length` of zero or less styles
    /// nothing but still moves the styling position like the original.
    pub fn set_styles(&mut self, length: Position, styles: &[u8]) -> bool {
        if self.entered_styling != 0 {
            return false;
        }
        self.entered_styling += 1;
        let count = usize::try_from(length).unwrap_or(0).min(styles.len());
        let cr = self.cb.set_styles(self.end_styled, &styles[..count]);
        self.end_styled += length;
        if !cr.is_empty() {
            let mh = DocModification::new(modification::CHANGE_STYLE | modification::USER, cr.start, cr.end - cr.start + 1, 0, None, 0, -1);
            self.notify_modified(mh);
        }
        self.entered_styling -= 1;
        true
    }

    pub fn get_end_styled(&self) -> Position {
        self.end_styled
    }

    pub fn ensure_styled_to(&mut self, pos: Position) {
        if self.entered_styling == 0 && pos > self.get_end_styled() {
            self.increment_style_clock();
            if self.pli.as_ref().is_some_and(|pli| !pli.use_container_lexing()) {
                let end_styled_to = self.line_start_position(self.get_end_styled());
                // SAFETY: the document is borrowed mutably for the whole call and only
                // reached through this pointer while the lexer runs.
                unsafe { interface::colourise(self, end_styled_to, pos) };
            } else {
                // Ask the watchers to style, and stop as soon as one responds.
                let mut index = 0;
                while pos > self.get_end_styled()
                    && let Some(watcher) = self.watchers.get(index)
                {
                    watcher.watcher.notify_style_needed(self, watcher.user_data, pos);
                    index += 1;
                }
            }
        }
    }

    pub fn style_to_adjusting_line_duration(&mut self, pos: Position) {
        let styling_start = self.get_end_styled();
        let ep_styling = ElapsedPeriod::new();
        self.ensure_styled_to(pos);
        let actions = usize::try_from(pos - styling_start).unwrap_or(usize::MAX);
        self.duration_style_one_byte.add_sample(actions, ep_styling.duration());
    }

    pub fn get_style_clock(&self) -> i32 {
        self.style_clock
    }

    pub fn increment_style_clock(&mut self) {
        // Cyclic increment to detect changes to styles
        const STYLE_CLOCK_MAX: i32 = 0x100000;
        self.style_clock = (self.style_clock + 1) % STYLE_CLOCK_MAX;
    }

    pub fn decoration_set_current_indicator(&mut self, indicator: i32) {
        self.decorations.set_current_indicator(indicator);
    }

    pub fn decoration_fill_range(&mut self, position: Position, value: i32, fill_length: Position) {
        let fr = self.decorations.fill_range(position, value, fill_length);
        if fr.changed {
            let mh = DocModification::new(modification::CHANGE_INDICATOR | modification::USER, fr.position, fr.fill_length, 0, None, 0, -1);
            self.notify_modified(mh);
        }
    }

    pub fn get_lex_interface(&self) -> Option<&LexInterface> {
        self.pli.as_deref()
    }

    pub fn get_lex_interface_mut(&mut self) -> Option<&mut LexInterface> {
        self.pli.as_deref_mut()
    }

    pub fn set_lex_interface(&mut self, lex_interface: Option<Box<LexInterface>>) {
        self.pli = lex_interface;
    }

    // View state

    pub fn set_view_state(&mut self, view: usize, vss: Option<Rc<dyn ViewState>>) {
        match vss {
            Some(vss) => {
                self.view_data.insert(view, vss);
            }
            None => {
                self.view_data.remove(&view);
            }
        }
    }

    pub fn get_view_state(&self, view: usize) -> Option<Rc<dyn ViewState>> {
        self.view_data.get(&view).cloned()
    }

    pub fn truncate_undo_comments(&mut self, action: i32) {
        for value in self.view_data.values() {
            value.truncate_undo(action);
        }
    }

    // Line state

    pub fn set_line_state(&mut self, line: Line, state: i32) -> i32 {
        let lines = self.lines_total();
        let state_previous = self.per_line_mut().state.set_line_state(line, state, lines);
        if state != state_previous {
            let mh = DocModification::new(modification::CHANGE_LINE_STATE, self.line_start(line), 0, 0, None, line, -1);
            self.notify_modified(mh);
        }
        state_previous
    }

    /// Extends the line state storage to `line` like the original.
    pub fn get_line_state(&mut self, line: Line) -> i32 {
        self.per_line_mut().state.line_state(line)
    }

    pub fn get_max_line_state(&self) -> Line {
        self.per_line().state.max_line_state()
    }

    pub fn change_lexer_state(&mut self, start: Position, end: Position) {
        let mh = DocModification::new(modification::LEXER_STATE, start, end - start, 0, None, 0, -1);
        self.notify_modified(mh);
    }

    // Margins and annotations

    fn styled_text(pla: &LineAnnotation, line: Line) -> StyledText<'_> {
        StyledText {
            length: pla.length(line) as usize,
            text: pla.text(line),
            multiple_styles: pla.multiple_styles(line),
            style: pla.style(line) as usize,
            styles: pla.styles(line),
        }
    }

    pub fn margin_styled_text(&self, line: Line) -> StyledText<'_> {
        Self::styled_text(&self.per_line().margin, line)
    }

    pub fn margin_set_text(&mut self, line: Line, text: Option<&[u8]>) {
        self.per_line_mut().margin.set_text(line, text);
        let mh = DocModification::new(modification::CHANGE_MARGIN, self.line_start(line), 0, 0, None, line, -1);
        self.notify_modified(mh);
    }

    pub fn margin_set_style(&mut self, line: Line, style: i32) {
        self.per_line_mut().margin.set_style(line, style);
        let mh = DocModification::new(modification::CHANGE_MARGIN, self.line_start(line), 0, 0, None, line, -1);
        self.notify_modified(mh);
    }

    pub fn margin_set_styles(&mut self, line: Line, styles: &[u8]) {
        self.per_line_mut().margin.set_styles(line, styles);
        let mh = DocModification::new(modification::CHANGE_MARGIN, self.line_start(line), 0, 0, None, line, -1);
        self.notify_modified(mh);
    }

    pub fn margin_clear_all(&mut self) {
        let max_editor_line = self.lines_total();
        for l in 0..max_editor_line {
            self.margin_set_text(l, None);
        }
        // Free remaining data
        self.per_line_mut().margin.clear_all();
    }

    pub fn annotation_styled_text(&self, line: Line) -> StyledText<'_> {
        Self::styled_text(&self.per_line().annotation, line)
    }

    pub fn annotation_set_text(&mut self, line: Line, text: Option<&[u8]>) {
        if line >= 0 && line < self.lines_total() {
            let lines_before = self.annotation_lines(line) as Line;
            self.per_line_mut().annotation.set_text(line, text);
            let lines_after = self.annotation_lines(line);
            let mut mh = DocModification::new(modification::CHANGE_ANNOTATION, self.line_start(line), 0, 0, None, line, -1);
            mh.annotation_lines_added = lines_after as Line - lines_before;
            self.notify_modified(mh);
        }
    }

    pub fn annotation_set_style(&mut self, line: Line, style: i32) {
        if line >= 0 && line < self.lines_total() {
            self.per_line_mut().annotation.set_style(line, style);
            let mh = DocModification::new(modification::CHANGE_ANNOTATION, self.line_start(line), 0, 0, None, line, -1);
            self.notify_modified(mh);
        }
    }

    pub fn annotation_set_styles(&mut self, line: Line, styles: &[u8]) {
        if line >= 0 && line < self.lines_total() {
            self.per_line_mut().annotation.set_styles(line, styles);
        }
    }

    pub fn annotation_lines(&self, line: Line) -> i32 {
        self.per_line().annotation.lines(line)
    }

    pub fn annotation_clear_all(&mut self) {
        if self.per_line().annotation.is_empty() {
            return;
        }
        let max_editor_line = self.lines_total();
        for l in 0..max_editor_line {
            self.annotation_set_text(l, None);
        }
        // Free remaining data
        self.per_line_mut().annotation.clear_all();
    }

    pub fn eol_annotation_styled_text(&self, line: Line) -> StyledText<'_> {
        Self::styled_text(&self.per_line().eol_annotation, line)
    }

    pub fn eol_annotation_set_text(&mut self, line: Line, text: Option<&[u8]>) {
        if line >= 0 && line < self.lines_total() {
            self.per_line_mut().eol_annotation.set_text(line, text);
            let mh = DocModification::new(modification::CHANGE_EOL_ANNOTATION, self.line_start(line), 0, 0, None, line, -1);
            self.notify_modified(mh);
        }
    }

    pub fn eol_annotation_set_style(&mut self, line: Line, style: i32) {
        if line >= 0 && line < self.lines_total() {
            self.per_line_mut().eol_annotation.set_style(line, style);
            let mh = DocModification::new(modification::CHANGE_EOL_ANNOTATION, self.line_start(line), 0, 0, None, line, -1);
            self.notify_modified(mh);
        }
    }

    pub fn eol_annotation_clear_all(&mut self) {
        if self.per_line().eol_annotation.is_empty() {
            return;
        }
        let max_editor_line = self.lines_total();
        for l in 0..max_editor_line {
            self.eol_annotation_set_text(l, None);
        }
        // Free remaining data
        self.per_line_mut().eol_annotation.clear_all();
    }

    // Watchers

    pub fn add_watcher(&mut self, watcher: Rc<dyn DocWatcher>, user_data: usize) -> bool {
        self.watchers.add(watcher, user_data)
    }

    pub fn remove_watcher(&mut self, watcher: &Rc<dyn DocWatcher>, user_data: usize) -> bool {
        self.watchers.remove(&**watcher, user_data)
    }

    /// The list for a watcher's owner that has to withdraw the watcher when it cannot
    /// reach the document. It is gone once the document is.
    pub fn watcher_list(&self) -> Weak<WatcherList> {
        Rc::downgrade(&self.watchers)
    }

    /// Calls `f` for each watcher present when the walk starts.
    fn for_each_watcher(&mut self, mut f: impl FnMut(&mut Self, &WatcherWithUserData)) {
        for index in 0..self.watchers.len() {
            let Some(watcher) = self.watchers.get(index) else {
                break;
            };
            f(self, &watcher);
        }
    }

    fn notify_modify_attempt(&mut self) {
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_modify_attempt(doc, watcher.user_data));
    }

    fn notify_save_point(&mut self, at_save_point: bool) {
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_save_point(doc, watcher.user_data, at_save_point));
    }

    fn notify_group_completed(&mut self) {
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_group_completed(doc, watcher.user_data));
    }

    fn notify_modified(&mut self, mh: DocModification) {
        if mh.modification_type & modification::INSERT_TEXT != 0 {
            self.decorations.insert_space(mh.position, mh.length);
        } else if mh.modification_type & modification::DELETE_TEXT != 0 {
            self.decorations.delete_range(mh.position, mh.length);
        }
        self.for_each_watcher(|doc, watcher| watcher.watcher.notify_modified(doc, &mh, watcher.user_data));
    }
}
