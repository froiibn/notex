//! Differential tests of the Rust ports of Scintilla's Editor (`src/sci/editor`) and
//! ScintillaBase (`src/sci/scintilla_base`) against the originals compiled unchanged
//! (`tests/native_sci_editor_oracle.cxx`).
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
//! same platform layer, whose list box and menu are in `sci_editor_popups_reference.rs`.
//! `sci_editor_application_reference.rs` has the application, and
//! `sci_base_application_reference.rs` what it does with a `ScintillaBase`.
//!
//! Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ops::Deref;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::{ptr, slice};

use super::sci_edit_view_oracle_reference::FakeScreenLineLayout;
use super::sci_view_oracle_reference::{l, lb, li, lrect, ltext, set_default_font, RecordingSurface, SurfacePlatform, TestPlatform, LOG, PIXEL_DIVISIONS, PLATFORM};
use crate::sci::document::UndoGroup;
use crate::sci::editor::{DragDrop, Editor, EditorHost, EditorResult, Message, NotificationData, PaintState, PasteShape, SelectionText, TextUnit, TickReason, WorkItems};
use crate::sci::elapsed_period::set_clock;
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::{Cursor, Window};
use crate::sci::scintilla_base::{ScintillaBase, ScintillaBaseHost, Windows};
use crate::sci::scintilla_types::{CharacterSource, MultiPaste, Technology};
use crate::sci::selection::{SelectionPosition, SelectionRange};
use crate::sci::surface::{set_platform, Surface, WindowId};
use crate::sci::{Line, Position, INVALID_POSITION};

#[path = "sci_editor_application_reference.rs"]
mod application;
#[path = "sci_editor_popups_reference.rs"]
mod popups;

use application::{Application, Config};
use popups::{log_popups, PortListBox, PortMenu};

type CallBack = extern "C" fn(editor: i32, call: i32, ints: *const i64, n_ints: usize, text: *const u8, n_text: usize, notification: *const c_void) -> i64;

unsafe extern "C" {
    fn notex_editor_oracle_start(call_back: Option<CallBack>, now: f64, step: f64, features: u32, quiet_measuring: i32, quiet_fonts: i32, divisions: i32, popups: i32);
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
    WindowDestroy,
    WindowShow,
    WindowPosition,
    CreateCallTipWindow,
    MenuShow,
    /// Made by the application's own lexer, on both sides.
    Lexer,
}

impl Call {
    fn from_number(number: i32) -> Self {
        assert!((0..=Self::Lexer as i32).contains(&number));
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
                | Self::Lexer
        )
    }
}

thread_local! {
    /// The application of the side that runs.
    static APPLICATION: RefCell<Option<Rc<Application>>> = const { RefCell::new(None) };
    static CLOCK_NOW: Cell<f64> = const { Cell::new(0.0) };
    static CLOCK_STEP: Cell<f64> = const { Cell::new(0.0) };
    static CLIENT: Cell<PRectangle> = const { Cell::new(PRectangle { left: 0.0, top: 0.0, right: 300.0, bottom: 200.0 }) };
    static MONITOR: Cell<PRectangle> = const { Cell::new(PRectangle { left: 0.0, top: 0.0, right: 300.0, bottom: 200.0 }) };
    static VISIBLE_ORIGIN: Cell<Point> = const { Cell::new(Point { x: 0.0, y: 0.0 }) };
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
    // The others are only for a ScintillaBase
    MenuCommand = 27,
    ContextMenu = 28,
    MoveImeCarets = 29,
    ImeIndicator = 30,
    ListSelect = 31,
    ListDoubleClick = 32,
    CallTipClick = 33,
    PaintCallTip = 34,
    KeyCommand = 35,
    /// Where the monitor is, whether the margin has a window, and the visible origin.
    Surroundings = 36,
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
                i32::from(config.popups),
            );
        }
        Self
    }
}

impl Drop for Original {
    fn drop(&mut self) {
        // SAFETY: removes the editors.
        unsafe { notex_editor_oracle_start(None, 0.0, 0.0, 0, 0, 0, 1, 0) };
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

/// The windows of an editor, all with numbers of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowKind {
    Main,
    Margin,
    List,
    CallTip,
}

impl WindowKind {
    fn window_of(self, editor: usize) -> WindowId {
        (self as usize * 1000 + editor + 1) as WindowId
    }
}

struct PortWindow(Cell<WindowId>);

impl PortWindow {
    /// A window that is there, or is created later.
    fn create(wid: Option<WindowId>) -> Rc<Self> {
        Rc::new(Self(Cell::new(wid.unwrap_or(ptr::null_mut()))))
    }
    fn editor(&self) -> usize {
        self.0.get() as usize % 1000 - 1
    }
    fn kind(&self) -> i64 {
        self.0.get() as i64 / 1000
    }
    /// A window that the application has made the editor destroy meanwhile. Windows ignores
    /// what is done with it.
    fn gone(&self) -> bool {
        if !self.created() {
            li(-320);
        }
        !self.created()
    }
}

impl Window for PortWindow {
    fn get_id(&self) -> WindowId {
        self.0.get()
    }
    fn assign(&self, wid: WindowId) {
        self.0.set(wid);
    }
    fn destroy(&self) {
        if self.created() {
            to_host(self.editor(), Call::WindowDestroy, &[self.kind()], &[], None);
        }
        self.0.set(ptr::null_mut());
    }
    fn get_client_position(&self) -> PRectangle {
        CLIENT.get()
    }
    fn set_position_relative(&self, rc: PRectangle, relative_to: &dyn Window) {
        lrect(rc);
        if !self.gone() {
            to_host(self.editor(), Call::WindowPosition, &[self.kind(), relative_to.get_id() as i64 / 1000], &[], None);
        }
    }
    fn show(&self, show: bool) {
        if !self.gone() {
            to_host(self.editor(), Call::WindowShow, &[self.kind(), show.into()], &[], None);
        }
    }
    fn invalidate_all(&self) {
        if !self.gone() {
            to_host(self.editor(), Call::WindowInvalidateAll, &[self.kind()], &[], None);
        }
    }
    fn get_position(&self) -> PRectangle {
        CLIENT.get()
    }
    fn set_position(&self, _rc: PRectangle) {}
    fn invalidate_rectangle(&self, rc: PRectangle) {
        let [left, top, right, bottom] = rectangle_ints(rc);
        if !self.gone() {
            to_host(self.editor(), Call::WindowInvalidateRectangle, &[left, top, right, bottom, self.kind()], &[], None);
        }
    }
    fn set_cursor(&self, curs: Cursor) {
        to_host(self.editor(), Call::WindowSetCursor, &[curs as i64], &[], None);
    }
    fn get_monitor_rect(&self, pt: Point) -> PRectangle {
        l(310.0);
        lpoint(pt);
        MONITOR.get()
    }
}

fn rectangle_ints(rc: PRectangle) -> [i64; 4] {
    [rc.left, rc.top, rc.right, rc.bottom].map(|value| value as i64)
}

/// The platform layer above the port, the same as `OracleEditor` and `OracleBase` in the
/// harness.
struct PortHost {
    number: usize,
    clipboard: RefCell<SelectionText>,
    list_box: Rc<PortListBox>,
    menu: Rc<PortMenu>,
}

impl PortHost {
    fn ask(&self, call: Call, ints: &[i64]) -> i64 {
        to_host(self.number, call, ints, &[], None)
    }
}

/// What it does is the same for both: `base_` functions are those of the layer below.
macro_rules! port_host {
    ($host:ident for $layer:ident { $($popups:item)* }) => {
        impl $host for PortHost {
            fn set_horizontal_scroll_pos(&self, editor: &$layer) {
                let x_offset = editor.model().x_offset;
                self.ask(Call::SetHorizontalScrollPos, &[x_offset.into()]);
            }
            fn modify_scroll_bars(&self, _editor: &$layer, n_max: Line, n_page: Line) -> bool {
                self.ask(Call::ModifyScrollBars, &[n_max as i64, n_page as i64]) != 0
            }
            fn copy(&self, editor: &$layer) {
                self.ask(Call::Copy, &[]);
                let empty = editor.model().sel.empty();
                if !empty {
                    Editor::copy_to_clipboard(editor, &editor.copy_selection_range(false).unwrap_or_default());
                }
            }
            fn paste(&self, editor: &$layer) -> EditorResult {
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
                // `ScintillaBase` is a host itself, with functions of the same names
                Editor::redraw(editor);
                Ok(())
            }
            fn claim_selection(&self, _editor: &$layer) {
                self.ask(Call::ClaimSelection, &[]);
            }
            fn notify_change(&self, _editor: &$layer) {
                self.ask(Call::NotifyChange, &[]);
            }
            fn notify_parent(&self, _editor: &$layer, scn: NotificationData) {
                to_host(self.number, Call::NotifyParent, &[], &[], Some(&scn));
            }
            fn copy_to_clipboard(&self, _editor: &$layer, selected_text: &SelectionText) {
                self.clipboard.replace(selected_text.clone());
                let ints = [selected_text.rectangular.into(), selected_text.line_copy.into(), selected_text.code_page.into(), selected_text.character_set.0.into()];
                to_host(self.number, Call::CopyToClipboard, &ints, selected_text.as_bytes(), None);
            }
            fn set_mouse_capture(&self, _editor: &$layer, on: bool) {
                self.ask(Call::SetMouseCapture, &[on.into()]);
            }
            fn have_mouse_capture(&self, _editor: &$layer) -> bool {
                self.ask(Call::HaveMouseCapture, &[]) != 0
            }
            fn utf8_from_encoded(&self, editor: &$layer, encoded: &[u8]) -> Vec<u8> {
                if editor.doc().dbcs_code_page == 65001 { encoded.to_vec() } else { encoded.iter().flat_map(|&ch| char::from(ch).to_string().into_bytes()).collect() }
            }
            fn encoded_from_utf8(&self, editor: &$layer, utf8: &[u8]) -> Vec<u8> {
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
            fn allocate_surface(&self, _editor: &$layer, technology: Technology) -> Option<Box<dyn Surface>> {
                l(110.0);
                li(technology.0.into());
                Some(Box::new(RecordingSurface))
            }
            fn def_wnd_proc(&self, _editor: &$layer, message: Message, w_param: usize, _l_param: isize) -> isize {
                self.ask(Call::DefWndProc, &[message.0.into(), w_param as i64]) as isize
            }

            fn redraw_rect(&self, editor: &$layer, rc: PRectangle) {
                self.ask(Call::RedrawRect, &rectangle_ints(rc));
                editor.base_redraw_rect(rc);
            }
            fn redraw(&self, editor: &$layer) {
                self.ask(Call::Redraw, &[]);
                editor.base_redraw();
            }
            fn scroll_text(&self, editor: &$layer, lines_to_move: Line) {
                self.ask(Call::ScrollText, &[lines_to_move as i64]);
                editor.base_scroll_text(lines_to_move);
            }
            fn notify_caret_move(&self, editor: &$layer) {
                self.ask(Call::NotifyCaretMove, &[]);
                editor.base_notify_caret_move();
            }
            fn update_system_caret(&self, editor: &$layer) {
                self.ask(Call::UpdateSystemCaret, &[]);
                editor.base_update_system_caret();
            }
            fn set_vertical_scroll_pos(&self, editor: &$layer) {
                self.ask(Call::SetVerticalScrollPos, &[editor.top_line.get() as i64]);
                editor.base_set_vertical_scroll_pos();
            }
            fn reconfigure_scroll_bars(&self, editor: &$layer) {
                self.ask(Call::ReconfigureScrollBars, &[]);
                editor.base_reconfigure_scroll_bars();
            }
            fn set_scroll_bars(&self, editor: &$layer) {
                self.ask(Call::SetScrollBars, &[]);
                editor.base_set_scroll_bars();
            }
            fn notify_focus(&self, editor: &$layer, focus: bool) {
                self.ask(Call::NotifyFocus, &[focus.into()]);
                editor.base_notify_focus(focus);
            }
            fn set_ctrl_id(&self, editor: &$layer, identifier: i32) {
                self.ask(Call::SetCtrlID, &[identifier.into()]);
                editor.base_set_ctrl_id(identifier);
            }
            fn notify_double_click(&self, editor: &$layer, pt: Point, modifiers: i32) {
                self.ask(Call::NotifyDoubleClick, &[pt.x as i64, pt.y as i64, modifiers.into()]);
                editor.base_notify_double_click(pt, modifiers);
            }
            fn key_default(&self, editor: &$layer, key: i32, modifiers: i32) -> i32 {
                self.ask(Call::KeyDefault, &[key.into(), modifiers.into()]);
                editor.base_key_default(key, modifiers)
            }
            fn display_cursor(&self, editor: &$layer, cursor: Cursor) {
                self.ask(Call::DisplayCursor, &[cursor as i64]);
                editor.base_display_cursor(cursor);
            }
            fn start_drag(&self, editor: &$layer) {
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
            fn fine_ticker_running(&self, _editor: &$layer, reason: TickReason) -> bool {
                self.ask(Call::TickerRunning, &[reason as i64]) != 0
            }
            fn fine_ticker_start(&self, _editor: &$layer, reason: TickReason, millis: i32, tolerance: i32) {
                self.ask(Call::TickerStart, &[reason as i64, millis.into(), tolerance.into()]);
            }
            fn fine_ticker_cancel(&self, _editor: &$layer, reason: TickReason) {
                self.ask(Call::TickerCancel, &[reason as i64]);
            }
            fn set_idle(&self, _editor: &$layer, on: bool) -> bool {
                self.ask(Call::SetIdle, &[on.into()]) != 0
            }
            fn queue_idle_work(&self, editor: &$layer, items: WorkItems, up_to: Position) {
                self.ask(Call::QueueIdleWork, &[items.0.into(), up_to as i64]);
                editor.base_queue_idle_work(items, up_to);
            }
            fn update_base_elements(&self, editor: &$layer) {
                self.ask(Call::UpdateBaseElements, &[]);
                editor.base_update_base_elements();
            }
            fn abandon_paint(&self, editor: &$layer) -> bool {
                self.ask(Call::AbandonPaint, &[]);
                editor.base_abandon_paint()
            }
            fn valid_code_page(&self, _editor: &$layer, code_page: i32) -> bool {
                self.ask(Call::ValidCodePage, &[code_page.into()]) != 0
            }

            $($popups)*
        }
    };
}

port_host!(EditorHost for Editor {});
port_host!(ScintillaBaseHost for ScintillaBase {
    fn get_visible_origin_in_main(&self, base: &ScintillaBase) -> Point {
        if base.w_margin.created() { VISIBLE_ORIGIN.get() } else { Point::default() }
    }
    fn create_call_tip_window(&self, base: &ScintillaBase, rc: PRectangle) {
        self.ask(Call::CreateCallTipWindow, &rectangle_ints(rc));
        let window = Rc::clone(&base.ct().w_call_tip);
        if !window.created() {
            window.assign(WindowKind::CallTip.window_of(self.number));
        }
    }
    fn add_to_pop_up(&self, _base: &ScintillaBase, label: &str, cmd: i32, enabled: bool) {
        self.menu.add(label, cmd, enabled);
    }
});

/// The port of either class.
enum PortLayer {
    Editor(Rc<Editor>),
    Base(Rc<ScintillaBase>),
}

impl Deref for PortLayer {
    type Target = Editor;
    fn deref(&self) -> &Editor {
        match self {
            Self::Editor(editor) => editor,
            Self::Base(base) => base,
        }
    }
}

struct Port {
    editors: [PortLayer; 2],
    /// What the editors refer to weakly.
    hosts: [Rc<PortHost>; 2],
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
        MONITOR.set(CLIENT.get());
        VISIBLE_ORIGIN.set(Point::default());
        let hosts = [0, 1].map(|number| Rc::new(PortHost { number, clipboard: RefCell::default(), list_box: PortListBox::create(number), menu: PortMenu::create(number) }));
        let editors = [0, 1].map(|number| {
            let host: Weak<PortHost> = Rc::downgrade(&hosts[number]);
            let (main, margin) = (PortWindow::create(Some(WindowKind::Main.window_of(number))), PortWindow::create(None));
            if config.popups {
                let PortHost { list_box, menu, .. } = &*hosts[number];
                let windows = Windows { main, margin, list_box: list_box.clone(), call_tip: PortWindow::create(None), popup: menu.clone() };
                PortLayer::Base(ScintillaBase::new(windows, host))
            } else {
                PortLayer::Editor(Editor::new(main, margin, host))
            }
        });
        Self { editors, hosts }
    }

    fn guarded<T: Default>(&self, editor: usize, result: EditorResult<T>) -> T {
        result.unwrap_or_else(|error| {
            self.editors[editor].error_status.set(error.status());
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
        if op as i32 > Op::Finalise as i32 {
            return self.popup_operation(editor, op, i, r);
        }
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
            _ => editor.finalise(),
        }
        Ok(0)
    }

    fn popup_operation(&self, number: usize, op: Op, i: [i64; 4], r: [f64; 4]) -> EditorResult<i64> {
        let PortLayer::Base(base) = &self.editors[number] else {
            return Ok(0);
        };
        let pt = Point::new(r[0], r[1]);
        match op {
            Op::MenuCommand => base.command(i[0] as i32)?,
            Op::ContextMenu => {
                lb(base.should_display_popup(pt));
                base.context_menu(pt)?;
            }
            Op::MoveImeCarets => base.move_ime_carets(i[0] as Position),
            Op::ImeIndicator => base.draw_ime_indicator(i[0] as i32, i[1] as Position),
            Op::ListSelect => {
                if base.ac.active() {
                    base.ac.lb.select(i[0] as i32);
                }
            }
            Op::ListDoubleClick => self.hosts[number].list_box.double_click(),
            Op::CallTipClick => {
                base.ct_mut().mouse_click(pt);
                base.call_tip_click();
            }
            Op::PaintCallTip => base.ct_mut().paint_ct(&mut RecordingSurface),
            Op::KeyCommand => return Ok(Editor::key_command(base, Message(i[0] as i32))?.into()),
            Op::Surroundings => {
                MONITOR.set(PRectangle::new(r[0], r[1], r[2], r[3]));
                base.w_margin.assign(if i[0] != 0 { WindowKind::Margin.window_of(number) } else { ptr::null_mut() });
                VISIBLE_ORIGIN.set(Point::new(i[1] as f64, i[2] as f64));
            }
            _ => {}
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
    fn log_state(&self, number: usize) {
        let editor = &*self.editors[number];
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
        if let PortLayer::Base(base) = &self.editors[number] {
            log_popups(base, &self.hosts[number].list_box, &self.hosts[number].menu);
        }
    }
}
