//! Differential tests of the Rust port of Scintilla's Editor (`src/sci/editor`) against
//! the original compiled unchanged (`tests/native_sci_editor_oracle.cxx`).
//!
//! Both sides are driven step by step by the same code: an `Application` per side sends
//! messages, presses keys, moves the mouse, lets timers tick and paints, and answers what
//! the editor tells it. Its decisions come from a seeded generator of its own, so the two
//! applications do the same as long as the two editors answer the same. When told, it
//! sends messages back from inside notifications and calls of the platform. Everything is
//! logged: results, output buffers, notifications with all fields, calls of the platform,
//! surface calls, and after each step the state of the editor and its document. The logs
//! must agree bit for bit after every step.
//!
//! This file has the two sides: the original through the harness, and the port with the
//! same platform layer. `sci_editor_application_reference.rs` has the application.
//!
//! Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::{ptr, slice};

use super::sci_edit_view_oracle_reference::FakeScreenLineLayout;
use super::sci_view_oracle_reference::{l, lb, li, ltext, set_default_font, RecordingSurface, SurfacePlatform, TestPlatform, LOG, PIXEL_DIVISIONS, PLATFORM};
use crate::sci::document::{DocumentError, Status, UndoGroup};
use crate::sci::editor::{DragDrop, Editor, EditorHost, EditorResult, Message, NotificationData, PaintState, PasteShape, SelectionText, TextUnit, TickReason, WorkItems};
use crate::sci::elapsed_period::set_clock;
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::{Cursor, Window};
use crate::sci::scintilla_types::{CharacterSource, MultiPaste, Technology};
use crate::sci::selection::{SelectionPosition, SelectionRange};
use crate::sci::surface::{set_platform, Surface, WindowId};
use crate::sci::{Line, Position, INVALID_POSITION};

#[path = "sci_editor_application_reference.rs"]
mod application;

use application::{Application, Config};

type CallBack = extern "C" fn(editor: i32, call: i32, ints: *const i64, n_ints: usize, text: *const u8, n_text: usize, notification: *const c_void) -> i64;

unsafe extern "C" {
    fn notex_editor_oracle_start(call_back: Option<CallBack>, now: f64, step: f64, features: u32, quiet_measuring: i32, quiet_fonts: i32, divisions: i32);
    fn notex_editor_oracle_send(editor: i32, message: u32, w_param: usize, l_param: isize) -> isize;
    fn notex_editor_oracle_operate(editor: i32, op: i32, ints: *const i64, reals: *const f64, text: *const u8, length: usize) -> i64;
    fn notex_editor_oracle_state(editor: i32);
    fn notex_editor_oracle_push(value: f64);
    fn notex_editor_oracle_take(length: *mut usize) -> *const f64;
    fn notex_editor_oracle_load(loader: *mut c_void, data: *const u8, length: usize) -> *mut c_void;
}

/// What an editor asks or tells its platform and application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
enum Call {
    SetHorizontalScrollPos,
    ModifyScrollBars,
    Copy,
    Paste,
    ClaimSelection,
    NotifyChange,
    NotifyParent,
    CopyToClipboard,
    SetMouseCapture,
    HaveMouseCapture,
    DefWndProc,
    RedrawRect,
    Redraw,
    ScrollText,
    NotifyCaretMove,
    UpdateSystemCaret,
    SetVerticalScrollPos,
    ReconfigureScrollBars,
    SetScrollBars,
    NotifyFocus,
    SetCtrlID,
    NotifyDoubleClick,
    KeyDefault,
    DisplayCursor,
    StartDrag,
    TickerRunning,
    TickerStart,
    TickerCancel,
    SetIdle,
    QueueIdleWork,
    UpdateBaseElements,
    AbandonPaint,
    ValidCodePage,
    WindowInvalidateAll,
    WindowInvalidateRectangle,
    WindowSetCursor,
}

impl Call {
    fn from_number(number: i32) -> Self {
        assert!((0..=Self::WindowSetCursor as i32).contains(&number));
        // SAFETY: the variants are numbered from 0 without gaps.
        unsafe { std::mem::transmute(number) }
    }

    /// Calls that the platform answers itself, so no application can send messages there.
    fn is_query(self) -> bool {
        matches!(
            self,
            Self::HaveMouseCapture
                | Self::TickerRunning
                | Self::ValidCodePage
                | Self::WindowInvalidateAll
                | Self::WindowInvalidateRectangle
                | Self::WindowSetCursor
                | Self::DefWndProc
        )
    }
}

thread_local! {
    /// The application of the side that runs.
    static APPLICATION: RefCell<Option<Rc<Application>>> = const { RefCell::new(None) };
    static CLOCK_NOW: Cell<f64> = const { Cell::new(0.0) };
    static CLOCK_STEP: Cell<f64> = const { Cell::new(0.0) };
    static CLIENT: Cell<PRectangle> = const { Cell::new(PRectangle { left: 0.0, top: 0.0, right: 300.0, bottom: 200.0 }) };
}

fn clock() -> f64 {
    let now = CLOCK_NOW.get();
    CLOCK_NOW.set(now + CLOCK_STEP.get());
    now
}

fn to_host(editor: usize, call: Call, ints: &[i64], text: &[u8], notification: Option<&NotificationData>) -> i64 {
    // A side that is being removed has no application any more.
    let application = APPLICATION.with(|application| application.borrow().clone());
    application.map_or(0, |application| application.answer(editor, call, ints, text, notification))
}

extern "C" fn call_back(editor: i32, call: i32, ints: *const i64, n_ints: usize, text: *const u8, n_text: usize, notification: *const c_void) -> i64 {
    // SAFETY: the harness passes live arrays, or null without a length, and the structure
    // whose layout the port copies.
    let (ints, text, notification) = unsafe {
        (
            if n_ints == 0 { &[] } else { slice::from_raw_parts(ints, n_ints) },
            if n_text == 0 { &[] } else { slice::from_raw_parts(text, n_text) },
            notification.cast::<NotificationData>().as_ref(),
        )
    };
    to_host(editor as usize, Call::from_number(call), ints, text, notification)
}

// ---------------------------------------------------------------- the two sides

/// What is done to an editor without a message. The numbers are the harness's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Paint = 1,
    Key = 2,
    ButtonDown = 3,
    RightButtonDown = 4,
    ButtonMove = 5,
    ButtonUp = 6,
    MouseLeave = 7,
    Tick = 8,
    Idle = 9,
    Focus = 10,
    Drop = 11,
    DragPosition = 12,
    Resize = 13,
    Character = 14,
    DwellEnd = 15,
    PasteShape = 16,
    IdleWork = 17,
    CancelModes = 18,
    Compose = 19,
    ComposeUndo = 20,
    ComposeCommit = 21,
    ScrollHorizontally = 22,
    ScrollVertically = 23,
    CopySelection = 24,
    Hit = 25,
    Finalise = 26,
}

trait Side {
    /// `WndProc` as the platform layer calls it: an exception becomes the status.
    fn send(&self, editor: usize, message: Message, w: usize, l: isize) -> isize;
    fn operate(&self, editor: usize, op: Op, ints: [i64; 4], reals: [f64; 4], text: &[u8]) -> i64;
    fn log(&self, value: f64);
    fn log_state(&self, editor: usize);
    fn take_log(&self) -> Vec<f64>;
}

struct Original;

impl Original {
    fn start(config: &Config) -> Self {
        let call_back: CallBack = call_back;
        // SAFETY: both editors are made anew.
        unsafe {
            notex_editor_oracle_start(
                Some(call_back),
                0.0,
                config.clock_step,
                config.features,
                i32::from(config.threads),
                i32::from(config.several_fonts),
                config.divisions,
            );
        }
        Self
    }
}

impl Drop for Original {
    fn drop(&mut self) {
        // SAFETY: removes the editors.
        unsafe { notex_editor_oracle_start(None, 0.0, 0.0, 0, 0, 0, 1) };
    }
}

impl Side for Original {
    fn send(&self, editor: usize, message: Message, w: usize, l: isize) -> isize {
        // SAFETY: the parameters are made for the message.
        unsafe { notex_editor_oracle_send(editor as i32, message.0 as u32, w, l) }
    }
    fn operate(&self, editor: usize, op: Op, ints: [i64; 4], reals: [f64; 4], text: &[u8]) -> i64 {
        // SAFETY: live arrays of the length that the harness reads.
        unsafe { notex_editor_oracle_operate(editor as i32, op as i32, ints.as_ptr(), reals.as_ptr(), text.as_ptr(), text.len()) }
    }
    fn log(&self, value: f64) {
        // SAFETY: appends to the log.
        unsafe { notex_editor_oracle_push(value) };
    }
    fn log_state(&self, editor: usize) {
        // SAFETY: reads the editor.
        unsafe { notex_editor_oracle_state(editor as i32) };
    }
    fn take_log(&self) -> Vec<f64> {
        let mut length = 0;
        // SAFETY: the array is copied before anything else is logged.
        unsafe {
            let values = notex_editor_oracle_take(&mut length);
            if length == 0 { Vec::new() } else { slice::from_raw_parts(values, length).to_vec() }
        }
    }
}

struct PortWindow {
    number: usize,
    wid: Cell<WindowId>,
}

impl PortWindow {
    fn create(number: usize, wid: usize) -> Rc<Self> {
        Rc::new(Self { number, wid: Cell::new(wid as WindowId) })
    }
}

impl Window for PortWindow {
    fn get_id(&self) -> WindowId {
        self.wid.get()
    }
    fn assign(&self, wid: WindowId) {
        self.wid.set(wid);
    }
    fn destroy(&self) {
        self.wid.set(ptr::null_mut());
    }
    fn get_client_position(&self) -> PRectangle {
        CLIENT.get()
    }
    fn set_position_relative(&self, _rc: PRectangle, _relative_to: &dyn Window) {}
    fn show(&self, _show: bool) {}
    fn invalidate_all(&self) {
        to_host(self.number, Call::WindowInvalidateAll, &[], &[], None);
    }
    fn get_position(&self) -> PRectangle {
        CLIENT.get()
    }
    fn set_position(&self, _rc: PRectangle) {}
    fn invalidate_rectangle(&self, rc: PRectangle) {
        to_host(self.number, Call::WindowInvalidateRectangle, &rectangle_ints(rc), &[], None);
    }
    fn set_cursor(&self, curs: Cursor) {
        to_host(self.number, Call::WindowSetCursor, &[curs as i64], &[], None);
    }
    fn get_monitor_rect(&self, _pt: Point) -> PRectangle {
        CLIENT.get()
    }
}

fn rectangle_ints(rc: PRectangle) -> [i64; 4] {
    [rc.left, rc.top, rc.right, rc.bottom].map(|value| value as i64)
}

/// The platform layer above the port, the same as `OracleEditor` in the harness.
struct PortHost {
    number: usize,
    clipboard: RefCell<SelectionText>,
}

impl PortHost {
    fn ask(&self, call: Call, ints: &[i64]) -> i64 {
        to_host(self.number, call, ints, &[], None)
    }
}

impl EditorHost for PortHost {
    fn set_horizontal_scroll_pos(&self, editor: &Editor) {
        let x_offset = editor.model().x_offset;
        self.ask(Call::SetHorizontalScrollPos, &[x_offset.into()]);
    }
    fn modify_scroll_bars(&self, _editor: &Editor, n_max: Line, n_page: Line) -> bool {
        self.ask(Call::ModifyScrollBars, &[n_max as i64, n_page as i64]) != 0
    }
    fn copy(&self, editor: &Editor) {
        self.ask(Call::Copy, &[]);
        let empty = editor.model().sel.empty();
        if !empty {
            editor.copy_to_clipboard(&editor.copy_selection_range(false).unwrap_or_default());
        }
    }
    fn paste(&self, editor: &Editor) -> EditorResult {
        self.ask(Call::Paste, &[]);
        let clipboard = self.clipboard.borrow().clone();
        let shape = if clipboard.rectangular {
            PasteShape::Rectangular
        } else if editor.selection_empty() && clipboard.line_copy {
            PasteShape::Line
        } else {
            PasteShape::Stream
        };
        {
            let _group = UndoGroup::new(editor.doc(), true);
            editor.clear_selections(editor.multi_paste_mode.get() == MultiPaste::Each);
            editor.insert_paste_shape(clipboard.as_bytes(), shape)?;
        }
        editor.redraw();
        Ok(())
    }
    fn claim_selection(&self, _editor: &Editor) {
        self.ask(Call::ClaimSelection, &[]);
    }
    fn notify_change(&self, _editor: &Editor) {
        self.ask(Call::NotifyChange, &[]);
    }
    fn notify_parent(&self, _editor: &Editor, scn: NotificationData) {
        to_host(self.number, Call::NotifyParent, &[], &[], Some(&scn));
    }
    fn copy_to_clipboard(&self, _editor: &Editor, selected_text: &SelectionText) {
        self.clipboard.replace(selected_text.clone());
        let ints = [selected_text.rectangular.into(), selected_text.line_copy.into(), selected_text.code_page.into(), selected_text.character_set.0.into()];
        to_host(self.number, Call::CopyToClipboard, &ints, selected_text.as_bytes(), None);
    }
    fn set_mouse_capture(&self, _editor: &Editor, on: bool) {
        self.ask(Call::SetMouseCapture, &[on.into()]);
    }
    fn have_mouse_capture(&self, _editor: &Editor) -> bool {
        self.ask(Call::HaveMouseCapture, &[]) != 0
    }
    fn utf8_from_encoded(&self, editor: &Editor, encoded: &[u8]) -> Vec<u8> {
        if editor.doc().dbcs_code_page == 65001 { encoded.to_vec() } else { encoded.iter().flat_map(|&ch| char::from(ch).to_string().into_bytes()).collect() }
    }
    fn encoded_from_utf8(&self, editor: &Editor, utf8: &[u8]) -> Vec<u8> {
        if editor.doc().dbcs_code_page == 65001 {
            return utf8.to_vec();
        }
        let mut result = Vec::new();
        let mut rest = utf8;
        while let [ch, after @ ..] = rest {
            rest = after;
            if ch & 0xFE == 0xC2
                && let [trail, after @ ..] = rest
            {
                result.push((ch << 6) | (trail & 0x3F));
                rest = after;
            } else {
                result.push(*ch);
            }
        }
        result
    }
    fn allocate_surface(&self, _editor: &Editor, technology: Technology) -> Option<Box<dyn Surface>> {
        l(110.0);
        li(technology.0.into());
        Some(Box::new(RecordingSurface))
    }
    fn def_wnd_proc(&self, _editor: &Editor, message: Message, w_param: usize, _l_param: isize) -> isize {
        self.ask(Call::DefWndProc, &[message.0.into(), w_param as i64]) as isize
    }

    fn redraw_rect(&self, editor: &Editor, rc: PRectangle) {
        self.ask(Call::RedrawRect, &rectangle_ints(rc));
        editor.base_redraw_rect(rc);
    }
    fn redraw(&self, editor: &Editor) {
        self.ask(Call::Redraw, &[]);
        editor.base_redraw();
    }
    fn scroll_text(&self, editor: &Editor, lines_to_move: Line) {
        self.ask(Call::ScrollText, &[lines_to_move as i64]);
        editor.base_scroll_text(lines_to_move);
    }
    fn notify_caret_move(&self, editor: &Editor) {
        self.ask(Call::NotifyCaretMove, &[]);
        editor.base_notify_caret_move();
    }
    fn update_system_caret(&self, editor: &Editor) {
        self.ask(Call::UpdateSystemCaret, &[]);
        editor.base_update_system_caret();
    }
    fn set_vertical_scroll_pos(&self, editor: &Editor) {
        self.ask(Call::SetVerticalScrollPos, &[editor.top_line.get() as i64]);
        editor.base_set_vertical_scroll_pos();
    }
    fn reconfigure_scroll_bars(&self, editor: &Editor) {
        self.ask(Call::ReconfigureScrollBars, &[]);
        editor.base_reconfigure_scroll_bars();
    }
    fn set_scroll_bars(&self, editor: &Editor) {
        self.ask(Call::SetScrollBars, &[]);
        editor.base_set_scroll_bars();
    }
    fn notify_focus(&self, editor: &Editor, focus: bool) {
        self.ask(Call::NotifyFocus, &[focus.into()]);
        editor.base_notify_focus(focus);
    }
    fn set_ctrl_id(&self, editor: &Editor, identifier: i32) {
        self.ask(Call::SetCtrlID, &[identifier.into()]);
        editor.base_set_ctrl_id(identifier);
    }
    fn notify_double_click(&self, editor: &Editor, pt: Point, modifiers: i32) {
        self.ask(Call::NotifyDoubleClick, &[pt.x as i64, pt.y as i64, modifiers.into()]);
        editor.base_notify_double_click(pt, modifiers);
    }
    fn key_default(&self, editor: &Editor, key: i32, modifiers: i32) -> i32 {
        self.ask(Call::KeyDefault, &[key.into(), modifiers.into()]);
        editor.base_key_default(key, modifiers)
    }
    fn display_cursor(&self, editor: &Editor, cursor: Cursor) {
        self.ask(Call::DisplayCursor, &[cursor as i64]);
        editor.base_display_cursor(cursor);
    }
    fn start_drag(&self, editor: &Editor) {
        editor.in_drag_drop.set(DragDrop::Dragging);
        editor.drop_went_outside.set(true);
        let drag = editor.drag();
        let effect = self.ask(Call::StartDrag, &[drag.length() as i64, drag.rectangular.into()]);
        if effect == 2 {
            return; // The mouse button going up ends it, as on GTK
        }
        if effect == 1 && editor.drop_went_outside.get() {
            editor.clear_selection();
        }
        editor.in_drag_drop.set(DragDrop::None);
        editor.set_drag_position(SelectionPosition::at(INVALID_POSITION));
    }
    fn fine_ticker_running(&self, _editor: &Editor, reason: TickReason) -> bool {
        self.ask(Call::TickerRunning, &[reason as i64]) != 0
    }
    fn fine_ticker_start(&self, _editor: &Editor, reason: TickReason, millis: i32, tolerance: i32) {
        self.ask(Call::TickerStart, &[reason as i64, millis.into(), tolerance.into()]);
    }
    fn fine_ticker_cancel(&self, _editor: &Editor, reason: TickReason) {
        self.ask(Call::TickerCancel, &[reason as i64]);
    }
    fn set_idle(&self, _editor: &Editor, on: bool) -> bool {
        self.ask(Call::SetIdle, &[on.into()]) != 0
    }
    fn queue_idle_work(&self, editor: &Editor, items: WorkItems, up_to: Position) {
        self.ask(Call::QueueIdleWork, &[items.0.into(), up_to as i64]);
        editor.base_queue_idle_work(items, up_to);
    }
    fn update_base_elements(&self, editor: &Editor) {
        self.ask(Call::UpdateBaseElements, &[]);
        editor.base_update_base_elements();
    }
    fn abandon_paint(&self, editor: &Editor) -> bool {
        self.ask(Call::AbandonPaint, &[]);
        editor.base_abandon_paint()
    }
    fn valid_code_page(&self, _editor: &Editor, code_page: i32) -> bool {
        self.ask(Call::ValidCodePage, &[code_page.into()]) != 0
    }
}

struct Port {
    editors: [Rc<Editor>; 2],
    /// Own what the editors refer to weakly.
    _hosts: [Rc<PortHost>; 2],
}

impl Port {
    fn start(config: &Config) -> Self {
        set_platform(Arc::new(TestPlatform));
        set_default_font(b"Verdana", 8);
        PIXEL_DIVISIONS.set(config.divisions);
        PLATFORM.set(SurfacePlatform {
            features: config.features,
            quiet_measuring: config.threads,
            quiet_fonts: config.several_fonts,
            screen_line_layout: Some(FakeScreenLineLayout::create),
        });
        LOG.with(|log| log.borrow_mut().clear());
        CLOCK_NOW.set(0.0);
        CLOCK_STEP.set(config.clock_step);
        set_clock(Some(clock));
        CLIENT.set(PRectangle::new(0.0, 0.0, 300.0, 200.0));
        let hosts = [0, 1].map(|number| Rc::new(PortHost { number, clipboard: RefCell::default() }));
        let editors = [0, 1].map(|number| {
            let host: Weak<PortHost> = Rc::downgrade(&hosts[number]);
            Editor::new(PortWindow::create(number, number + 1), PortWindow::create(number, 0), host)
        });
        Self { editors, _hosts: hosts }
    }

    fn guarded<T: Default>(&self, editor: usize, result: EditorResult<T>) -> T {
        result.unwrap_or_else(|error| {
            let status = match error {
                DocumentError::Failure(status) => status,
                _ => Status::FAILURE,
            };
            self.editors[editor].error_status.set(status);
            li(-99);
            T::default()
        })
    }

    fn paint(editor: &Editor, rc: PRectangle, everything: bool) {
        editor.paint_state.set(PaintState::Painting);
        editor.rc_paint.set(rc);
        editor.painting_all_text.set(everything);
        editor.paint(&mut RecordingSurface, rc);
        if editor.paint_state.get() == PaintState::Abandoned {
            // Painting area was insufficient to cover new styling or brace highlight positions
            li(-77);
            editor.paint_state.set(PaintState::Painting);
            editor.rc_paint.set(editor.get_client_rectangle());
            editor.painting_all_text.set(true);
            editor.paint(&mut RecordingSurface, editor.rc_paint.get());
        }
        editor.paint_state.set(PaintState::NotPainting);
    }

    fn operation(&self, editor: usize, op: Op, i: [i64; 4], r: [f64; 4], text: &[u8]) -> EditorResult<i64> {
        let editor = &*self.editors[editor];
        let pt = Point::new(r[0], r[1]);
        let rc = PRectangle::new(r[0], r[1], r[2], r[3]);
        let sp = || SelectionPosition::new(i[0] as Position, i[1] as Position);
        match op {
            Op::Paint => Self::paint(editor, rc, i[0] != 0),
            Op::Key => {
                let (result, consumed) = editor.key_down_with_modifiers(i[0] as i32, i[1] as i32)?;
                return Ok(i64::from(result) * 2 + i64::from(consumed));
            }
            Op::ButtonDown => editor.button_down_with_modifiers(pt, i[0] as u32, i[1] as i32),
            Op::RightButtonDown => editor.right_button_down_with_modifiers(pt, i[0] as u32, i[1] as i32),
            Op::ButtonMove => editor.button_move_with_modifiers(pt, i[0] as u32, i[1] as i32),
            Op::ButtonUp => editor.button_up_with_modifiers(pt, i[0] as u32, i[1] as i32)?,
            Op::MouseLeave => editor.mouse_leave(),
            Op::Tick => editor.tick_for([TickReason::Caret, TickReason::Scroll, TickReason::Widen, TickReason::Dwell, TickReason::Platform][i[0] as usize]),
            Op::Idle => return Ok(editor.idle().into()),
            Op::Focus => editor.set_focus_state(i[0] != 0),
            Op::Drop => editor.drop_at(sp(), text, i[2] != 0, i[3] != 0)?,
            Op::DragPosition => editor.set_drag_position(sp()),
            Op::Resize => {
                CLIENT.set(rc);
                editor.change_size();
            }
            Op::Character => editor.insert_character(text, CharacterSource(i[0] as i32))?,
            Op::DwellEnd => editor.dwell_end(i[0] != 0),
            Op::PasteShape => editor.insert_paste_shape(text, [PasteShape::Stream, PasteShape::Rectangular, PasteShape::Line][i[0] as usize])?,
            Op::IdleWork => editor.idle_work(),
            Op::CancelModes => editor.cancel_modes(),
            Op::Compose => {
                editor.clear_before_tentative_start()?;
                editor.doc().tentative_start();
                editor.insert_character(text, CharacterSource::TentativeInput)?;
            }
            Op::ComposeUndo => {
                let mut doc = editor.doc();
                if doc.tentative_active() {
                    doc.tentative_undo()?;
                }
            }
            Op::ComposeCommit => editor.doc().tentative_commit(),
            Op::ScrollHorizontally => editor.horizontal_scroll_to(i[0] as i32),
            Op::ScrollVertically => editor.scroll_to(i[0] as Line, i[1] != 0),
            Op::CopySelection => {
                let text = editor.copy_selection_range(i[0] != 0).filter(|text| !text.is_empty());
                lb(text.is_some());
                if let Some(text) = text {
                    ltext(text.as_bytes());
                    lb(text.rectangular);
                    lb(text.line_copy);
                    li(text.code_page.into());
                    li(text.character_set.0.into());
                }
            }
            Op::Hit => {
                lb(editor.point_in_selection(pt));
                lb(editor.point_in_sel_margin(pt));
                li(editor.get_margin_cursor(pt) as i64);
                li(editor.line_from_location(pt) as i64);
            }
            Op::Finalise => editor.finalise(),
        }
        Ok(0)
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        set_clock(None);
        PLATFORM.set(SurfacePlatform { features: u32::MAX, quiet_measuring: false, quiet_fonts: false, screen_line_layout: None });
        PIXEL_DIVISIONS.set(1);
    }
}

fn hash(bytes: &[u8]) -> i64 {
    bytes.iter().fold(2_166_136_261_u32, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619)).into()
}

fn lsp(sp: SelectionPosition) {
    li(sp.position() as i64);
    li(sp.virtual_space() as i64);
}

fn lrange(range: SelectionRange) {
    lsp(range.caret);
    lsp(range.anchor);
}

fn lpoint(pt: Point) {
    l(pt.x);
    l(pt.y);
}

impl Side for Port {
    fn send(&self, editor: usize, message: Message, w: usize, l: isize) -> isize {
        // SAFETY: the parameters are made for the message.
        self.guarded(editor, unsafe { self.editors[editor].wnd_proc(message, w, l) })
    }
    fn operate(&self, editor: usize, op: Op, ints: [i64; 4], reals: [f64; 4], text: &[u8]) -> i64 {
        self.guarded(editor, self.operation(editor, op, ints, reals, text))
    }
    fn log(&self, value: f64) {
        l(value);
    }
    fn take_log(&self) -> Vec<f64> {
        LOG.with(|log| log.take())
    }
    /// As `OracleEditor::LogState`.
    fn log_state(&self, editor: usize) {
        let editor = &*self.editors[editor];
        let mut doc = editor.doc();
        let model = editor.model();
        lb(model.in_overstrike);
        li(model.x_offset.into());
        lb(model.track_line_width);
        lb(model.caret.active);
        lb(model.caret.on);
        li(model.caret.period.into());
        lsp(model.pos_drag);
        li(model.braces[0] as i64);
        li(model.braces[1] as i64);
        li(model.braces_match_style.into());
        li(model.highlight_guide_column.into());
        lb(model.has_focus);
        let sel = &model.sel;
        li(sel.count() as i64);
        li(sel.main() as i64);
        li(sel.sel_type as i64);
        lb(sel.move_extends());
        for range in sel.ranges_copy() {
            lrange(range);
        }
        lrange(sel.rectangular_copy());
        li(model.hotspot.to_range().start as i64);
        li(model.hotspot.to_range().end as i64);
        li(model.hover_indicator_pos as i64);
        li(model.wrap_width.into());
        li(model.change_history_option.into());
        li(model.undo_selection_history_option.into());
        lb(model.need_redo_remembered);
        li(-1);
        lb(editor.styles_valid.get());
        li(editor.technology.get().0.into());
        li(editor.cursor_mode.get().0.into());
        lb(editor.horizontal_scroll_bar_visible.get());
        li(editor.scroll_width.get().into());
        lb(editor.vertical_scroll_bar_visible.get());
        lb(editor.end_at_last_line.get());
        lpoint(editor.last_click.get());
        li(editor.last_click_time.get().into());
        li(editor.dwell_delay.get().into());
        li(editor.ticks_to_dwell.get().into());
        lb(editor.dwelling.get());
        li(match editor.selection_unit.get() {
            TextUnit::Character => 0,
            TextUnit::Word => 1,
            TextUnit::SubLine => 2,
            TextUnit::WholeLine => 3,
        });
        lpoint(editor.pt_mouse_last.get());
        li(match editor.in_drag_drop.get() {
            DragDrop::None => 0,
            DragDrop::Initial => 1,
            DragDrop::Dragging => 2,
        });
        lb(editor.drop_went_outside.get());
        lsp(editor.pos_drop.get());
        li(editor.last_x_chosen.get().into());
        let target = editor.target_range.get();
        lsp(target.start);
        lsp(target.end);
        li(editor.search_flags.get().into());
        li(editor.top_line.get() as i64);
        li(match editor.paint_state.get() {
            PaintState::NotPainting => 0,
            PaintState::Painting => 1,
            PaintState::Abandoned => 2,
        });
        lb(editor.redraw_pending_text.get());
        lb(editor.redraw_pending_margin.get());
        li(editor.error_status.get().0.into());
        li(editor.ctrl_id.get().into());
        li(editor.view().line_width_max_seen.into());
        ltext(editor.drag().as_bytes());
        li(-2);
        editor.private_state().into_iter().for_each(l);
        li(-3);
        let vs = editor.vs();
        li(vs.line_height.into());
        li(vs.max_ascent as i64);
        li(vs.max_descent as i64);
        li(vs.fixed_column_width.into());
        li(vs.text_start.into());
        li(vs.ms.len() as i64);
        li(vs.styles.len() as i64);
        li(vs.mask_in_line.into());
        li(vs.mask_draw_in_text.into());
        li(vs.zoom_level.into());
        l(vs.space_width);
        l(vs.tab_width);
        li(-4);
        let length = doc.length();
        let mut bytes = vec![0; length as usize];
        for styles in [false, true] {
            if styles {
                doc.get_style_range(&mut bytes, 0);
            } else {
                doc.get_char_range(&mut bytes, 0);
            }
            li(length as i64);
            li(hash(&bytes));
        }
        li(doc.get_end_styled() as i64);
        li(doc.dbcs_code_page.into());
        li(doc.eol_mode.0.into());
        lb(doc.is_read_only());
        lb(doc.can_undo());
        lb(doc.can_redo());
        lb(doc.is_save_point());
        li(doc.undo_current().into());
        li(doc.undo_actions().into());
        lb(doc.tentative_active());
        li(doc.undo_sequence_depth().into());
        l(doc.duration_style_one_byte.duration());
        li(-5);
        let lines = doc.lines_total();
        li(lines as i64);
        li(model.pcs.lines_in_doc() as i64);
        li(model.pcs.lines_displayed() as i64);
        lb(model.pcs.hidden_lines());
        for line in 0..lines {
            li(doc.line_start(line) as i64);
            li(doc.get_level(line).into());
            li(doc.get_mark(line, false).into());
            li(doc.get_line_state(line).into());
            lb(model.pcs.visible(line));
            lb(model.pcs.expanded(line));
            li(model.pcs.height(line).into());
            li(doc.annotation_lines(line).into());
            li(doc.margin_styled_text(line).length as i64);
            li(doc.eol_annotation_styled_text(line).length as i64);
        }
        li(-6);
        for decoration in doc.decorations.view() {
            li(decoration.indicator().into());
            let mut pos = 0;
            while pos < length {
                let end = decoration.end_run(pos);
                li(end as i64);
                li(decoration.value_at(pos).into());
                if end <= pos {
                    break;
                }
                pos = end;
            }
        }
    }
}
