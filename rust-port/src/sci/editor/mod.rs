// Rust port of Scintilla's Editor.h and Editor.cxx: the main code for the edit control.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The editor: everything between the messages of an application and the document, model
//! and views of `crate::sci`. The original is split here by topic, one file each; this
//! file holds the state. `host` is the seam to what the original overrides in
//! `ScintillaBase` and `ScintillaWin`, `dispatch` and its neighbours are `WndProc`.
//!
//! # Re-entrancy
//!
//! Nearly everything the editor does tells somebody: the application through
//! `notify_parent`, the platform through scroll bars, capture and timers, and itself
//! through the document's watchers. NoteX answers notifications by sending messages to the
//! same editor, so any method can run inside any other, as in the original. Therefore:
//!
//! - Every method takes `&self`. The state is in `Cell`s, and in one `RefCell` each for the
//!   model, the styles, the two views, the key map, the dragged text and the host.
//! - **No borrow of a `RefCell` and nothing borrowed from a document is alive across a call
//!   that can reach the application.** Those are the host's functions, except the ones
//!   `host` lists as queries, and every document method that changes or styles the
//!   document. Values are copied out first and read again afterwards, at the places where
//!   the original reads its fields again. A borrow that is too long is a panic, which the
//!   tests provoke by answering every notification with messages, and not undefined
//!   behaviour.
//! - Both views can need styled text: printing, and finding the fold block to highlight.
//!   The editor takes these apart into steps and styles between them with no borrow.
//! - A changing document is reached through `DocumentRef`, see `document::handle`. `doc()`
//!   adds a reference, so a document that the application swaps for another while it is
//!   changing lives until the change is complete. The original uses it after it is freed.
//! - The editor is in an `Rc` and `wnd_proc` keeps a reference, so an application may
//!   destroy the window from a notification.
//!
//! # Differences that follow from Rust rather than from behaviour
//!
//! - Exceptions are `Err(DocumentError)` (`EditorResult`), returned with the same partial
//!   effects. As in the original the platform layer turns one that leaves `wnd_proc` into
//!   `error_status`.
//! - Scintilla enum classes are transparent numbers, since applications pass any number.
//! - A host that is gone, as while it is being dropped, answers as `DetachedHost`.
//! - Reading a message's pointers is `unsafe` and confined to `params` and the `dispatch`
//!   files.

mod caret;
mod clipboard;
mod commands;
mod dispatch;
mod doc_watcher;
mod folding;
mod host;
mod lines;
mod messages;
mod mouse;
mod movement;
mod notification;
mod notify;
mod painting;
pub(in crate::sci) mod params;
mod search;
mod selecting;
mod styling;
mod text;
mod viewport;
mod wrapping;

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::{Rc, Weak};

pub(in crate::sci) use host::with_editor_functions;
pub use host::{DetachedHost, EditorHost};
pub use messages::Message;
pub use notification::NotificationData;
#[allow(unused_imports, reason = "the editor's API, not used by the product yet")]
pub use params::{RangeToFormatFull, TextRangeFull, TextToFindFull};

use caret::XYScrollOptions;
use doc_watcher::EditorWatcher;

use super::document::{find_option, modification, ActionDuration, DocWatcher, DocumentError, DocumentRef, Status};
use super::edit_model::EditModel;
use super::edit_view::EditView;
use super::geometry::{PRectangle, Point};
use super::key_map::KeyMap;
use super::margin_view::MarginView;
use super::platform_window::Window;
use super::scintilla_types::{
    AutomaticFold, CaretPolicy, CaretSticky, CharacterSet, CursorShape, IdleStyling, MarginOption, MultiPaste, Technology, Update, VirtualSpace, VisiblePolicy, TIME_FOREVER,
};
use super::selection::{SelectionPosition, SelectionSegment};
use super::surface::Surface;
use super::view_style::ViewStyle;
use super::{Line, Position, INVALID_POSITION};

/// What an operation gives that an exception may leave in the original.
pub type EditorResult<T = ()> = Result<T, DocumentError>;

/// When the platform has a way to generate an event before painting, accumulate the
/// styling range and other work items needed to avoid unnecessary work inside the paint
/// handler (`WorkNeeded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkNeeded {
    pub items: WorkItems,
    pub up_to: Position,
}

/// `WorkItems`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkItems(pub i32);

impl WorkItems {
    pub const NONE: Self = Self(0);
    pub const STYLE: Self = Self(1);
    pub const UPDATE_UI: Self = Self(2);

    pub const fn has(self, test: Self) -> bool {
        self.0 & test.0 != 0
    }
}

impl WorkNeeded {
    pub fn need(&mut self, items: WorkItems, pos: Position) {
        if items.has(WorkItems::STYLE) && self.up_to < pos {
            self.up_to = pos;
        }
        self.items = WorkItems(self.items.0 | items.0);
    }
}

/// A piece of text selected for copying or dragging, along with encoding and selection
/// format information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionText {
    s: Vec<u8>,
    pub rectangular: bool,
    pub line_copy: bool,
    pub code_page: i32,
    pub character_set: CharacterSet,
}

impl Default for SelectionText {
    fn default() -> Self {
        Self { s: Vec::new(), rectangular: false, line_copy: false, code_page: 0, character_set: CharacterSet::Ansi }
    }
}

impl SelectionText {
    /// `Copy`. To avoid truncating the contents of the clipboard when pasted where the
    /// clipboard contains NUL characters, replace NUL characters by spaces.
    pub fn new(mut s: Vec<u8>, code_page: i32, character_set: CharacterSet, rectangular: bool, line_copy: bool) -> Self {
        for byte in s.iter_mut().filter(|byte| **byte == 0) {
            *byte = b' ';
        }
        Self { s, rectangular, line_copy, code_page, character_set }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.s
    }

    pub fn length(&self) -> usize {
        self.s.len()
    }

    pub fn is_empty(&self) -> bool {
        self.s.is_empty()
    }
}

/// The range of lines that need to be wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrapPending {
    /// When there are wraps pending, will be in document range.
    pub start: Line,
    /// May be `LINE_LARGE` to indicate all of document after start.
    pub end: Line,
}

impl Default for WrapPending {
    fn default() -> Self {
        Self { start: Self::LINE_LARGE, end: Self::LINE_LARGE }
    }
}

impl WrapPending {
    pub const LINE_LARGE: Line = 0x7ff_ffff;

    pub fn wrapped(&mut self, line: Line) {
        if self.start == line {
            self.start += 1;
        }
    }

    pub fn needs_wrap(&self) -> bool {
        self.start < self.end
    }

    /// Whether the range became larger.
    pub fn add_range(&mut self, line_start: Line, line_end: Line) -> bool {
        let needed_wrap = self.needs_wrap();
        let mut changed = false;
        if self.start > line_start {
            self.start = line_start;
            changed = true;
        }
        if self.end < line_end || !needed_wrap {
            self.end = line_end;
            changed = true;
        }
        changed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretPolicySlop {
    pub policy: CaretPolicy,
    /// Pixels for X, lines for Y.
    pub slop: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretPolicies {
    pub x: CaretPolicySlop,
    pub y: CaretPolicySlop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisiblePolicySlop {
    pub policy: VisiblePolicy,
    /// Pixels for X, lines for Y.
    pub slop: i32,
}

/// What a click and then a drag selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextUnit {
    Character,
    Word,
    SubLine,
    WholeLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragDrop {
    None,
    Initial,
    Dragging,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintState {
    NotPainting,
    Painting,
    Abandoned,
}

/// Why a timer ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickReason {
    Caret,
    Scroll,
    Widen,
    Dwell,
    Platform,
}

/// Default background ticker period for caret blinking, auto-scroll, ...
pub const TICKER_INTERVAL: i32 = 100;
/// Ticker period for reflecting measured width to widen scroll bar.
pub const TICKER_INTERVAL_WIDEN: i32 = 50;
/// Default tolerance is 1/10 of tick interval.
pub const TICKER_TOLERANCE_FRACTION: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMapping {
    Same,
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteShape {
    Stream,
    Rectangular,
    Line,
}

/// How much to wrap in one go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapScope {
    /// All lines which need wrapping.
    All,
    /// Currently visible lines.
    Visible,
    /// What fits into an idle period.
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceType {
    Basic,
    Patterns,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddNumber {
    One,
    Each,
}

/// A document line and one of its display lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct LineDocSub {
    line_doc: Line,
    sub_line: Line,
}

// Expect to take around 1 microsecond to wrap one byte of text.
// Allow for systems 10 times faster or 100 times slower.
const WRAP_ONE_BYTE_EXPECTED: f64 = 1.0 / 1_000_000.0;
const WRAP_ONE_BYTE_MINIMUM: f64 = WRAP_ONE_BYTE_EXPECTED / 100.0;
const WRAP_ONE_BYTE_MAXIMUM: f64 = WRAP_ONE_BYTE_EXPECTED * 10.0;

/// A surface to measure on for one call.
fn lend<'a>(surface: &'a mut Option<Box<dyn Surface>>) -> Option<&'a mut (dyn Surface + 'a)> {
    match surface {
        Some(surface) => Some(&mut **surface),
        None => None,
    }
}

/// `Editor`. Fields are public where `ScintillaBase` and the platform layers use them.
pub struct Editor {
    me: Weak<Editor>,
    host: RefCell<Weak<dyn EditorHost>>,
    /// What the document knows this editor by.
    watcher: Rc<dyn DocWatcher>,

    /// The Scintilla parent window.
    pub w_main: Rc<dyn Window>,
    /// May be separate when using a scroll view for `w_main`.
    pub w_margin: Rc<dyn Window>,

    // Optimization that avoids superfluous invalidations
    pub redraw_pending_text: Cell<bool>,
    pub redraw_pending_margin: Cell<bool>,

    /// Style resources may be expensive to allocate so are cached between uses.
    /// When a style attribute is changed, this cache is flushed.
    pub styles_valid: Cell<bool>,
    vs: RefCell<ViewStyle>,
    pub technology: Cell<Technology>,
    pub size_rgba_image: Cell<Point>,
    scale_rgba_image: Cell<f32>,

    margin_view: RefCell<MarginView>,
    view: RefCell<EditView>,
    /// The base class `EditModel`.
    model: RefCell<Box<EditModel>>,

    pub cursor_mode: Cell<CursorShape>,

    pub mouse_down_captures: Cell<bool>,
    pub mouse_wheel_captures: Cell<bool>,

    pub horizontal_scroll_bar_visible: Cell<bool>,
    pub scroll_width: Cell<i32>,
    pub vertical_scroll_bar_visible: Cell<bool>,
    pub end_at_last_line: Cell<bool>,
    pub caret_sticky: Cell<CaretSticky>,
    pub margin_options: Cell<MarginOption>,
    pub mouse_selection_rectangular_switch: Cell<bool>,
    pub multiple_selection: Cell<bool>,
    pub additional_selection_typing: Cell<bool>,
    pub multi_paste_mode: Cell<MultiPaste>,

    pub virtual_space_options: Cell<VirtualSpace>,

    kmap: RefCell<KeyMap>,

    pub last_click: Cell<Point>,
    pub last_click_time: Cell<u32>,
    pub double_click_close_threshold: Cell<Point>,
    pub dwell_delay: Cell<i32>,
    pub ticks_to_dwell: Cell<i32>,
    pub dwelling: Cell<bool>,
    pub selection_unit: Cell<TextUnit>,
    pub pt_mouse_last: Cell<Point>,
    auto_scroll_ticks_to_wait: Cell<i32>,
    pub drag_drop_enabled: Cell<bool>,
    pub in_drag_drop: Cell<DragDrop>,
    pub drop_went_outside: Cell<bool>,
    pub pos_drop: Cell<SelectionPosition>,
    hot_spot_click_pos: Cell<Position>,
    pub last_x_chosen: Cell<i32>,
    line_anchor_pos: Cell<Position>,
    original_anchor_pos: Cell<Position>,
    word_select_anchor_start_pos: Cell<Position>,
    word_select_anchor_end_pos: Cell<Position>,
    word_select_initial_caret_pos: Cell<Position>,
    pub target_range: Cell<SelectionSegment>,
    /// `find_option` flags.
    pub search_flags: Cell<i32>,
    pub top_line: Cell<Line>,
    pos_top_line: Cell<Position>,
    length_for_encode: Cell<Position>,

    need_update_ui: Cell<Update>,
    update_text_start: Cell<Position>,

    pub paint_state: Cell<PaintState>,
    paint_abandoned_by_styling: Cell<bool>,
    pub rc_paint: Cell<PRectangle>,
    pub painting_all_text: Cell<bool>,
    pub will_redraw_all: Cell<bool>,
    pub work_needed: Cell<WorkNeeded>,
    pub idle_styling: Cell<IdleStyling>,
    pub need_idle_styling: Cell<bool>,

    /// `modification` flags.
    pub mod_event_mask: Cell<i32>,
    pub command_events: Cell<bool>,

    drag: RefCell<SelectionText>,

    pub caret_policies: Cell<CaretPolicies>,

    visible_policy: Cell<VisiblePolicySlop>,

    search_anchor: Cell<Position>,

    pub recording_macro: Cell<bool>,

    fold_automatic: Cell<AutomaticFold>,

    // Wrapping support
    wrap_pending: Cell<WrapPending>,
    duration_wrap_one_byte: Cell<ActionDuration>,
    inside_wrap_scroll: Cell<bool>,
    scroll_to_after_wrap: Cell<Option<LineDocSub>>,

    pub convert_pastes: Cell<bool>,

    /// The control's identifier, sent with notifications.
    pub ctrl_id: Cell<i32>,
    pub error_status: Cell<Status>,
}

impl Editor {
    /// An editor over two windows that may not be created yet, with a new document. The
    /// host normally owns the editor, so the editor refers to it weakly.
    pub fn new(w_main: Rc<dyn Window>, w_margin: Rc<dyn Window>, host: Weak<dyn EditorHost>) -> Rc<Self> {
        let editor = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            host: RefCell::new(host),
            watcher: Rc::new(EditorWatcher::new(me)),
            w_main,
            w_margin,
            redraw_pending_text: Cell::new(false),
            redraw_pending_margin: Cell::new(false),
            styles_valid: Cell::new(false),
            vs: RefCell::default(),
            technology: Cell::new(Technology::Default),
            size_rgba_image: Cell::default(),
            scale_rgba_image: Cell::new(100.0),
            margin_view: RefCell::new(MarginView::new()),
            view: RefCell::new(EditView::new()),
            model: RefCell::new(EditModel::new()),
            cursor_mode: Cell::new(CursorShape::Normal),
            mouse_down_captures: Cell::new(true),
            mouse_wheel_captures: Cell::new(true),
            horizontal_scroll_bar_visible: Cell::new(true),
            scroll_width: Cell::new(2000),
            vertical_scroll_bar_visible: Cell::new(true),
            end_at_last_line: Cell::new(true),
            caret_sticky: Cell::new(CaretSticky::Off),
            margin_options: Cell::new(MarginOption::None),
            mouse_selection_rectangular_switch: Cell::new(false),
            multiple_selection: Cell::new(false),
            additional_selection_typing: Cell::new(false),
            multi_paste_mode: Cell::new(MultiPaste::Once),
            virtual_space_options: Cell::new(VirtualSpace::None),
            kmap: RefCell::new(KeyMap::new()),
            last_click: Cell::default(),
            last_click_time: Cell::new(0),
            double_click_close_threshold: Cell::new(Point::new(3.0, 3.0)),
            dwell_delay: Cell::new(TIME_FOREVER),
            ticks_to_dwell: Cell::new(TIME_FOREVER),
            dwelling: Cell::new(false),
            selection_unit: Cell::new(TextUnit::Character),
            pt_mouse_last: Cell::default(),
            auto_scroll_ticks_to_wait: Cell::new(0),
            drag_drop_enabled: Cell::new(true),
            in_drag_drop: Cell::new(DragDrop::None),
            drop_went_outside: Cell::new(false),
            pos_drop: Cell::new(SelectionPosition::at(INVALID_POSITION)),
            hot_spot_click_pos: Cell::new(INVALID_POSITION),
            last_x_chosen: Cell::new(0),
            line_anchor_pos: Cell::new(0),
            original_anchor_pos: Cell::new(0),
            word_select_anchor_start_pos: Cell::new(0),
            word_select_anchor_end_pos: Cell::new(0),
            word_select_initial_caret_pos: Cell::new(-1),
            target_range: Cell::default(),
            search_flags: Cell::new(find_option::NONE),
            top_line: Cell::new(0),
            pos_top_line: Cell::new(0),
            length_for_encode: Cell::new(-1),
            need_update_ui: Cell::new(Update::Content),
            update_text_start: Cell::new(INVALID_POSITION),
            paint_state: Cell::new(PaintState::NotPainting),
            paint_abandoned_by_styling: Cell::new(false),
            rc_paint: Cell::default(),
            painting_all_text: Cell::new(false),
            will_redraw_all: Cell::new(false),
            work_needed: Cell::default(),
            idle_styling: Cell::new(IdleStyling::None),
            need_idle_styling: Cell::new(false),
            mod_event_mask: Cell::new(modification::EVENT_MASK_ALL),
            command_events: Cell::new(true),
            drag: RefCell::default(),
            caret_policies: Cell::new(CaretPolicies {
                x: CaretPolicySlop { policy: CaretPolicy::Slop | CaretPolicy::Even, slop: 50 },
                y: CaretPolicySlop { policy: CaretPolicy::Even, slop: 0 },
            }),
            visible_policy: Cell::new(VisiblePolicySlop { policy: VisiblePolicy::None, slop: 0 }),
            search_anchor: Cell::new(0),
            recording_macro: Cell::new(false),
            fold_automatic: Cell::new(AutomaticFold::None),
            wrap_pending: Cell::default(),
            duration_wrap_one_byte: Cell::new(ActionDuration::new(WRAP_ONE_BYTE_EXPECTED, WRAP_ONE_BYTE_MINIMUM, WRAP_ONE_BYTE_MAXIMUM)),
            inside_wrap_scroll: Cell::new(false),
            scroll_to_after_wrap: Cell::new(None),
            convert_pastes: Cell::new(true),
            ctrl_id: Cell::new(0),
            error_status: Cell::new(Status::OK),
        });
        editor.watch();
        editor.set_representations();
        editor
    }

    /// Use another host, for a layer that is made after the editor.
    pub fn set_host(&self, host: Weak<dyn EditorHost>) {
        self.host.replace(host);
    }

    fn host(&self) -> Rc<dyn EditorHost> {
        self.host.borrow().upgrade().unwrap_or_else(|| Rc::new(DetachedHost))
    }

    // Access to the state. See the rule in the module's header before keeping one of these
    // in a variable.

    pub fn model(&self) -> Ref<'_, EditModel> {
        Ref::map(self.model.borrow(), |model| &**model)
    }

    pub fn model_mut(&self) -> RefMut<'_, EditModel> {
        RefMut::map(self.model.borrow_mut(), |model| &mut **model)
    }

    pub fn vs(&self) -> Ref<'_, ViewStyle> {
        self.vs.borrow()
    }

    pub fn vs_mut(&self) -> RefMut<'_, ViewStyle> {
        self.vs.borrow_mut()
    }

    pub fn view(&self) -> Ref<'_, EditView> {
        self.view.borrow()
    }

    pub fn view_mut(&self) -> RefMut<'_, EditView> {
        self.view.borrow_mut()
    }

    pub fn margin_view(&self) -> Ref<'_, MarginView> {
        self.margin_view.borrow()
    }

    pub fn margin_view_mut(&self) -> RefMut<'_, MarginView> {
        self.margin_view.borrow_mut()
    }

    pub fn kmap(&self) -> Ref<'_, KeyMap> {
        self.kmap.borrow()
    }

    pub fn kmap_mut(&self) -> RefMut<'_, KeyMap> {
        self.kmap.borrow_mut()
    }

    /// What `SCI_SETLENGTHFORENCODE` set, for `SCI_ENCODEDFROMUTF8`. Negative without.
    pub fn length_for_encode(&self) -> Position {
        self.length_for_encode.get()
    }

    /// The dragged text. A copy, because dropping it changes the document.
    pub fn drag(&self) -> SelectionText {
        self.drag.borrow().clone()
    }

    pub fn set_drag(&self, text: SelectionText) {
        self.drag.replace(text);
    }

    /// The document, kept alive by the reference returned.
    pub fn doc(&self) -> DocumentRef {
        self.model.borrow().document.clone()
    }

    /// The state that no other layer uses, in the order in which the test against the
    /// original reads it there.
    #[cfg(test)]
    pub fn private_state(&self) -> Vec<f64> {
        let size = self.size_rgba_image.get();
        let work = self.work_needed.get();
        let wrap = self.wrap_pending.get();
        let flag = |value: bool| f64::from(u8::from(value));
        vec![
            size.x,
            size.y,
            f64::from(self.scale_rgba_image.get()),
            self.hot_spot_click_pos.get() as f64,
            self.line_anchor_pos.get() as f64,
            self.original_anchor_pos.get() as f64,
            self.word_select_anchor_start_pos.get() as f64,
            self.word_select_anchor_end_pos.get() as f64,
            self.word_select_initial_caret_pos.get() as f64,
            self.pos_top_line.get() as f64,
            f64::from(self.need_update_ui.get().0),
            self.update_text_start.get() as f64,
            flag(self.paint_abandoned_by_styling.get()),
            flag(self.will_redraw_all.get()),
            f64::from(work.items.0),
            work.up_to as f64,
            flag(self.need_idle_styling.get()),
            self.search_anchor.get() as f64,
            wrap.start as f64,
            wrap.end as f64,
            self.duration_wrap_one_byte.get().duration(),
            flag(self.inside_wrap_scroll.get()),
            flag(self.scroll_to_after_wrap.get().is_some()),
        ]
    }
}
