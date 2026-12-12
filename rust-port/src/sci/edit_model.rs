// Rust port of Scintilla's EditModel.h and EditModel.cxx: the editor state that must be
// visible to EditView.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Differences that follow from Rust rather than from behaviour:
// - The model is created boxed (`EditModel::new`) because, as in the original, its
//   address is the key of its view state in the document. It must stay in its box.
// - The document is shared and reference counted, so the model holds it as a pointer
//   it added a reference to and releases when dropped, as the original does.
// - `ModelState` keeps its two histories in `RefCell`s: the document reaches it through
//   a shared `Rc<dyn ViewState>` to truncate them.
// - `UniqueString` is `Option<Box<[u8]>>`; text ends at the first NUL as `strlen` would.
// - Scintilla enum classes are `i32` with constant modules so that any value the
//   original can hold can be stored.
// - Drawing state that belongs to the view half of stage 4 is held without being
//   interpreted: `reprs` (`SpecialRepresentations`, in PositionCache) is an opaque box,
//   and `SurfaceMode`, the viewport `Point` and `LineLayout::wrapWidthInfinite` are
//   defined here until they are unified with `surface.rs`, `geometry.rs` and
//   `position_cache.rs`.

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::rc::Rc;

use super::contraction_state::ContractionState;
use super::document::{document_option, Document, ForwardRange, ViewState, CP_UTF8};
use super::selection::{InSelection, Selection, SelectionPosition};
use super::{Line, Position, INVALID_POSITION};

/// `StyleBraceBad`.
pub const STYLE_BRACE_BAD: i32 = 35;

/// `LineLayout::wrapWidthInfinite`. To be taken from `position_cache.rs` once merged.
pub const WRAP_WIDTH_INFINITE: i32 = 0x7ffffff;

/// `Scintilla::IMEInteraction`.
pub mod ime_interaction {
    pub const WINDOWED: i32 = 0;
    pub const INLINE: i32 = 1;
}

/// `Scintilla::Bidirectional`.
pub mod bidirectional {
    pub const DISABLED: i32 = 0;
    pub const L2R: i32 = 1;
    pub const R2L: i32 = 2;
}

/// `Scintilla::FoldFlag`.
pub mod fold_flag {
    pub const NONE: i32 = 0x0000;
    pub const LINE_BEFORE_EXPANDED: i32 = 0x0002;
    pub const LINE_BEFORE_CONTRACTED: i32 = 0x0004;
    pub const LINE_AFTER_EXPANDED: i32 = 0x0008;
    pub const LINE_AFTER_CONTRACTED: i32 = 0x0010;
    pub const LEVEL_NUMBERS: i32 = 0x0040;
    pub const LINE_STATE: i32 = 0x0080;
}

/// `Scintilla::FoldDisplayTextStyle`.
pub mod fold_display_text_style {
    pub const HIDDEN: i32 = 0;
    pub const STANDARD: i32 = 1;
    pub const BOXED: i32 = 2;
}

/// `Scintilla::ChangeHistoryOption`.
pub mod change_history_option {
    pub const DISABLED: i32 = 0;
    pub const ENABLED: i32 = 1;
    pub const MARKERS: i32 = 2;
    pub const INDICATORS: i32 = 4;
}

/// `Scintilla::UndoSelectionHistoryOption`.
pub mod undo_selection_history_option {
    pub const DISABLED: i32 = 0;
    pub const ENABLED: i32 = 1;
    pub const SCROLL: i32 = 2;
}

/// `SurfaceMode` from Platform.h: how text is measured and drawn. To be unified with
/// `surface.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SurfaceMode {
    pub code_page: i32,
    pub bidi_r2l: bool,
}

/// A point in pixels, the `Point` of Geometry.h. To be unified with `geometry.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The caret blink state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    pub active: bool,
    pub on: bool,
    pub period: i32,
}

impl Caret {
    /// Default caret period in milliseconds.
    pub const PERIOD_CARET: i32 = 500;
}

impl Default for Caret {
    fn default() -> Self {
        Self { active: false, on: false, period: Self::PERIOD_CARET }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoRedo {
    Undo,
    Redo,
}

/// A serialized selection with the top line at the time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionWithScroll {
    pub selection: String,
    pub top_line: Line,
}

/// Selection stack is sparse so use a map.
pub type SelectionStack = BTreeMap<i32, SelectionWithScroll>;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionHistory {
    pub index_current: i32,
    pub ss_current: String,
    pub stack: SelectionStack,
}

/// The selections remembered for undo and redo, held by the document for each view.
#[derive(Debug, Default)]
pub struct ModelState {
    pub history_for_undo: RefCell<SelectionHistory>,
    pub history_for_redo: RefCell<SelectionHistory>,
}

impl ModelState {
    pub fn remember_selection_for_undo(&self, index: i32, sel: &Selection) {
        let mut history = self.history_for_undo.borrow_mut();
        history.index_current = index;
        history.ss_current = sel.to_string();
    }

    pub fn forget_selection_for_undo(&self) {
        self.history_for_undo.borrow_mut().index_current = -1;
    }

    pub fn remember_selection_onto_stack(&self, index: i32, top_line: Line) {
        let mut history = self.history_for_undo.borrow_mut();
        if history.index_current >= 0 && index == history.index_current.wrapping_add(1) {
            // Don't overwrite initial selection save if most recent action was coalesced
            let selection = history.ss_current.clone();
            history.stack.insert(index, SelectionWithScroll { selection, top_line });
        }
    }

    pub fn remember_selection_for_redo_onto_stack(&self, index: i32, sel: &Selection, top_line: Line) {
        self.history_for_redo.borrow_mut().stack.insert(index, SelectionWithScroll { selection: sel.to_string(), top_line });
    }

    pub fn selection_from_stack(&self, index: i32, history: UndoRedo) -> SelectionWithScroll {
        let sh = match history {
            UndoRedo::Undo => self.history_for_undo.borrow(),
            UndoRedo::Redo => self.history_for_redo.borrow(),
        };
        sh.stack.get(&index).cloned().unwrap_or_default()
    }
}

/// Removes `index` and everything after it, but only when `index` itself is present:
/// the original erases from `find(index)`, which is the end when it is absent.
fn truncate_stack(stack: &mut SelectionStack, index: i32) {
    if stack.contains_key(&index) {
        stack.split_off(&index);
    }
}

impl ViewState for ModelState {
    fn truncate_undo(&self, index: i32) {
        truncate_stack(&mut self.history_for_undo.borrow_mut().stack, index);
        truncate_stack(&mut self.history_for_redo.borrow_mut().stack, index);
    }
}

/// What the editor provides to the model about its viewport (the original's pure
/// virtual functions).
pub trait EditModelViewport {
    fn top_line_of_main(&self) -> Line;
    fn get_visible_origin_in_main(&self) -> Point;
    fn lines_on_screen(&self) -> Line;
}

/// The editor state that must be visible to the view.
pub struct EditModel {
    pub in_overstrike: bool,
    /// Horizontal scrolled amount in pixels.
    pub x_offset: i32,
    pub track_line_width: bool,

    /// `SpecialRepresentations`, owned by the view half of stage 4.
    pub reprs: Option<Box<dyn Any>>,
    pub caret: Caret,
    pub pos_drag: SelectionPosition,
    pub braces: [Position; 2],
    pub braces_match_style: i32,
    pub highlight_guide_column: i32,
    pub has_focus: bool,
    pub sel: Selection,
    pub primary_selection: bool,
    pub copy_separator: Vec<u8>,

    pub ime_interaction: i32,
    pub bidirectional: i32,

    pub fold_flags: i32,
    pub fold_display_text_style: i32,
    default_fold_display_text: Option<Box<[u8]>>,
    pub pcs: ContractionState,
    // Hotspot support
    pub hotspot: ForwardRange,
    pub hotspot_single_line: bool,
    pub hover_indicator_pos: Position,

    pub change_history_option: i32,

    // Wrapping support
    pub wrap_width: i32,

    /// The document, with a reference added by this model.
    pub(crate) pdoc: NonNull<Document>,

    pub undo_selection_history_option: i32,
    pub need_redo_remembered: bool,
    pub model_state: Option<Rc<ModelState>>,
}

/// Text up to its first NUL, `None` when that is empty (`IsNullOrEmpty`).
fn unique_string_copy(text: Option<&[u8]>) -> Option<Box<[u8]>> {
    let text = text?;
    let text = text.iter().position(|&byte| byte == 0).map_or(text, |end| &text[..end]);
    if text.is_empty() { None } else { Some(Box::from(text)) }
}

impl EditModel {
    /// A model with a new empty document.
    pub fn new() -> Box<Self> {
        let pdoc = NonNull::from(Box::leak(Document::new(document_option::DEFAULT)));
        let mut model = Box::new(Self {
            in_overstrike: false,
            x_offset: 0,
            track_line_width: false,
            reprs: None,
            caret: Caret::default(),
            pos_drag: SelectionPosition::at(INVALID_POSITION),
            braces: [INVALID_POSITION, INVALID_POSITION],
            braces_match_style: STYLE_BRACE_BAD,
            highlight_guide_column: 0,
            has_focus: false,
            sel: Selection::new(),
            primary_selection: true,
            copy_separator: Vec::new(),
            ime_interaction: ime_interaction::WINDOWED,
            bidirectional: bidirectional::DISABLED,
            fold_flags: fold_flag::NONE,
            fold_display_text_style: fold_display_text_style::HIDDEN,
            default_fold_display_text: None,
            pcs: ContractionState::new(),
            hotspot: ForwardRange::default(),
            hotspot_single_line: true,
            hover_indicator_pos: INVALID_POSITION,
            change_history_option: change_history_option::DISABLED,
            wrap_width: WRAP_WIDTH_INFINITE,
            pdoc,
            undo_selection_history_option: undo_selection_history_option::DISABLED,
            need_redo_remembered: false,
            model_state: None,
        });
        model.pdoc_mut().add_ref();
        // The original picks a 32 or 64 bit line type from `pdoc->IsLarge()`; the Rust
        // contraction state always uses `isize`.
        model
    }

    /// The key of this model's view state in the document: its address.
    pub fn view_key(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }

    pub fn pdoc(&self) -> &Document {
        // SAFETY: the model holds a reference to the document, which keeps it alive.
        unsafe { self.pdoc.as_ref() }
    }

    pub fn pdoc_mut(&mut self) -> &mut Document {
        // SAFETY: as for `pdoc`; the document is not otherwise borrowed through this model.
        unsafe { self.pdoc.as_mut() }
    }

    /// The document pointer, for sharing it with another view.
    pub fn pdoc_ptr(&self) -> *mut Document {
        self.pdoc.as_ptr()
    }

    pub fn bidirectional_enabled(&self) -> bool {
        self.bidirectional != bidirectional::DISABLED && CP_UTF8 == self.pdoc().dbcs_code_page
    }

    pub fn bidirectional_r2l(&self) -> bool {
        self.bidirectional == bidirectional::R2L
    }

    pub fn current_surface_mode(&self) -> SurfaceMode {
        SurfaceMode { code_page: self.pdoc().dbcs_code_page, bidi_r2l: self.bidirectional_r2l() }
    }

    /// Sets the text shown after folded lines that have none of their own. The text
    /// ends at its first NUL; `None` or empty text removes it.
    pub fn set_default_fold_display_text(&mut self, text: Option<&[u8]>) {
        self.default_fold_display_text = unique_string_copy(text);
    }

    pub fn get_default_fold_display_text(&self) -> Option<&[u8]> {
        self.default_fold_display_text.as_deref()
    }

    pub fn get_fold_display_text(&self, line_doc: Line) -> Option<&[u8]> {
        if self.fold_display_text_style == fold_display_text_style::HIDDEN || self.pcs.expanded(line_doc) {
            return None;
        }

        self.pcs.fold_display_text(line_doc).or(self.default_fold_display_text.as_deref())
    }

    pub fn line_end_in_selection(&self, line_doc: Line) -> InSelection {
        let pos_after_line_end = self.pdoc().line_start(line_doc.wrapping_add(1));
        self.sel.in_selection_for_eol(pos_after_line_end)
    }

    pub fn virtual_space_for_line(&self, line_doc: Line) -> Position {
        self.sel.virtual_space_for(self.pdoc().line_end(line_doc))
    }

    pub fn get_mark(&self, line: Line) -> i32 {
        self.pdoc().get_mark(line, self.change_history_option & change_history_option::MARKERS != 0)
    }

    /// Finds or creates this view's `ModelState` in the document when undo selection
    /// history is on. A view state of another type leaves `model_state` empty.
    pub fn ensure_model_state(&mut self) {
        if self.model_state.is_none() && self.undo_selection_history_option != undo_selection_history_option::DISABLED {
            let key = self.view_key();
            if let Some(vss) = self.pdoc().get_view_state(key) {
                let any: Rc<dyn Any> = vss;
                self.model_state = any.downcast::<ModelState>().ok();
            } else {
                let model_state = Rc::new(ModelState::default());
                self.model_state = Some(Rc::clone(&model_state));
                self.pdoc_mut().set_view_state(key, Some(model_state));
            }
        }
    }

    pub fn change_undo_selection_history(&mut self, undo_selection_history_option_new: i32) {
        self.undo_selection_history_option = undo_selection_history_option_new;
        if self.undo_selection_history_option == undo_selection_history_option::DISABLED {
            self.model_state = None;
            let key = self.view_key();
            self.pdoc_mut().set_view_state(key, None);
        }
    }
}

impl Drop for EditModel {
    fn drop(&mut self) {
        let key = self.view_key();
        self.pdoc_mut().set_view_state(key, None);
        // SAFETY: the document came from `Box::leak` (here or in the view that shared
        // it) and this model holds one of its references.
        unsafe { Document::release(self.pdoc.as_ptr()) };
    }
}
