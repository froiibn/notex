//! Differential tests of the Rust port of Scintilla's editor window
//! (`src/sci/win32/scintilla_win`) against the original ScintillaWin.cxx with the rest of
//! Scintilla, compiled unchanged (`tests/native_sci_scintilla_win_oracle.cxx`).
//!
//! Each script of random operations from a seed runs twice, first with an original window
//! and then with one of the port: real windows in the same place of a desktop that is never
//! shown, with a parent that plays the application. Everything that happens goes into one
//! log of text: results of messages, notifications, calls of surfaces and of Direct2D, and
//! after every operation the state of the document, the selection, the scroll bars, the
//! focus, the mouse capture, the system caret, timers, popups and the area to be painted.
//! The two logs must be the same line by line.
//!
//! Nothing here reaches the user's session. The keyboard, the input method, the clipboard,
//! timers, the mouse cursor, settings and OLE are those of
//! `scintilla_win::test_support::Session`, which both sides call, and the input method is
//! switched off for the thread.
//!
//! Not compared, as the original's behaviour is undefined or differs on purpose (see
//! `scintilla_win/mod.rs`): a change of the technology or the end of the window while it
//! calls the application, a composition with fewer attributes than characters, text
//! without its terminating NUL on the clipboard or in a drop, the buffer of a WM_GETTEXT
//! that fails, a structure for reconversion that is
//! too small, `WM_PAINT` inside `WM_PAINT`, registering the classes a second time, and what
//! `settle_selection` tells. Scripts also avoid what never ends in the original: pasting a
//! rectangle where lines are wrapped, and what `forget_first_click` and `Op::Within` tell.
//! Not covered at all: how real Direct2D, OLE and input methods behave.
//!
//! Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr};
use std::fmt::{self, Debug, Write};
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use windows_sys::core::{w, BOOL, HRESULT, PCWSTR, PSTR};
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, POINTL, RECT, WPARAM};
use windows_sys::Win32::Globalization::WideCharToMultiByte;
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, CreateCompatibleDC, DeleteDC, GetDC, GetUpdateRect, InvalidateRect, ReleaseDC, UpdateWindow};
use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::EM_GETSEL;
use windows_sys::Win32::UI::Input::Ime::{ImmDisableIME, CANDIDATEFORM, COMPOSITIONFORM, HIMC, RECONVERTSTRING};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetFocus, SetFocus, HKL, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::sci_view_oracle_reference::Rng;
use crate::sci::editor::{Message, NotificationData};
use crate::sci::scintilla_types::Notification;
use crate::sci::surface::set_platform;
use crate::sci::win32::platform::Win32Platform;
use crate::sci::win32::scintilla_win::test_support::{
    self, allocate_font, end_session, reconvert_fields, session, start_session, DragCalls, DragStep, OtherProgram, Session, TestServices,
};
use crate::sci::win32::scintilla_win::seam::DroppedData;
use crate::sci::win32::scintilla_win::{register_classes, release_resources, system, SCINTILLA_CLASS_NAME};
use crate::sci::win32::test_support::{change_screen, on_private_desktop, override_dpi, DpiOverride, FakeScreen};

unsafe extern "C" {
    fn notex_win_oracle_register_classes(instance: *mut c_void) -> i32;
    fn notex_win_oracle_release_resources() -> i32;
    fn notex_win_oracle_prepare_again();
    fn notex_win_oracle_override_dpi(window_dpi: u32, scale_percent: i32);
    fn notex_win_oracle_drag_call(hwnd: HWND, call: i32, data: i32, keys: u32, x: i32, y: i32, effect: *mut u32) -> HRESULT;
    fn notex_win_oracle_query_dragged(format: *const FORMATETC) -> HRESULT;
    fn notex_win_oracle_get_dragged(format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT;
    fn notex_win_oracle_canonical_format(format: *mut FORMATETC) -> HRESULT;
    fn notex_win_oracle_formats(direction: u32, counts: *const i32, length: usize) -> HRESULT;
    fn notex_win_oracle_live_targets() -> i32;
    fn notex_win_oracle_set_exception_message(text: *const u8, length: usize);
    fn notex_win_oracle_fold(hwnd: HWND, text: *const u8, length: usize, folded: *mut u8);
}

// The functions that the original calls in place of the system's, with the names of
// native_sci_scintilla_win_system.h.

macro_rules! export_system {
    ($($export:ident = $name:ident($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {$(
        #[unsafe(no_mangle)]
        unsafe extern "system" fn $export($($arg: $type),*) $(-> $result)? {
            // SAFETY: passed on.
            unsafe { system::$name($($arg),*) }
        }
    )*};
}

export_system! {
    notex_win_get_key_state = get_key_state(key: i32) -> i16;
    notex_win_get_keyboard_layout = get_keyboard_layout(thread: u32) -> HKL;
    notex_win_get_locale_info_a = get_locale_info_a(locale: u32, kind: u32, data: PSTR, length: i32) -> i32;
    notex_win_imm_get_context = imm_get_context(hwnd: HWND) -> HIMC;
    notex_win_imm_release_context = imm_release_context(hwnd: HWND, himc: HIMC) -> BOOL;
    notex_win_imm_get_composition_string = imm_get_composition_string(himc: HIMC, index: u32, buffer: *mut c_void, length: u32) -> i32;
    notex_win_imm_set_composition_string = imm_set_composition_string(himc: HIMC, index: u32, comp: *const c_void, comp_length: u32, read: *const c_void, read_length: u32) -> BOOL;
    notex_win_imm_set_composition_window = imm_set_composition_window(himc: HIMC, form: *const COMPOSITIONFORM) -> BOOL;
    notex_win_imm_set_candidate_window = imm_set_candidate_window(himc: HIMC, form: *const CANDIDATEFORM) -> BOOL;
    notex_win_imm_set_composition_font = imm_set_composition_font(himc: HIMC, font: *const windows_sys::Win32::Graphics::Gdi::LOGFONTW) -> BOOL;
    notex_win_imm_notify_ime = imm_notify_ime(himc: HIMC, action: u32, index: u32, value: u32) -> BOOL;
    notex_win_imm_escape = imm_escape(hkl: HKL, himc: HIMC, escape: u32, data: *mut c_void) -> LRESULT;
    notex_win_register_clipboard_format = register_clipboard_format(name: PCWSTR) -> u32;
    notex_win_is_clipboard_format_available = is_clipboard_format_available(format: u32) -> BOOL;
    notex_win_open_clipboard = open_clipboard(hwnd: HWND) -> BOOL;
    notex_win_close_clipboard = close_clipboard() -> BOOL;
    notex_win_empty_clipboard = empty_clipboard() -> BOOL;
    notex_win_get_clipboard_data = get_clipboard_data(format: u32) -> HANDLE;
    notex_win_set_clipboard_data = set_clipboard_data(format: u32, data: HANDLE) -> HANDLE;
    notex_win_sleep = sleep(milliseconds: u32);
    notex_win_set_timer = set_timer(hwnd: HWND, id: usize, elapse: u32, function: TIMERPROC) -> usize;
    notex_win_set_coalescable_timer = set_coalescable_timer(hwnd: HWND, id: usize, elapse: u32, function: TIMERPROC, tolerance: u32) -> usize;
    notex_win_kill_timer = kill_timer(hwnd: HWND, id: usize) -> BOOL;
    notex_win_get_tick_count = get_tick_count() -> u32;
    notex_win_get_message_time = get_message_time() -> i32;
    notex_win_msg_wait_for_multiple_objects = msg_wait_for_multiple_objects(count: u32, handles: *const HANDLE, wait_all: BOOL, milliseconds: u32, wake_mask: u32) -> u32;
    notex_win_track_mouse_event = track_mouse_event(event: *mut TRACKMOUSEEVENT) -> BOOL;
    notex_win_set_cursor = set_cursor(cursor: HCURSOR) -> HCURSOR;
    notex_win_track_popup_menu = track_popup_menu(menu: HMENU, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rc: *const RECT) -> BOOL;
    notex_win_system_parameters_info = system_parameters_info(action: u32, parameter: u32, value: *mut c_void, win_ini: u32) -> BOOL;
    notex_win_get_caret_blink_time = get_caret_blink_time() -> u32;
    notex_win_notify_win_event = notify_win_event(event: u32, hwnd: HWND, object: i32, child: i32);
    notex_win_def_window_proc = def_window_proc(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
}

#[unsafe(no_mangle)]
unsafe extern "system" fn notex_win_get_cursor_pos(point: *mut POINT) -> BOOL {
    let pt = test_support::cursor_pos();
    if let Some(pt) = pt {
        unsafe { point.write(pt) };
    }
    pt.is_some().into()
}

/// # Safety
/// `text` is valid for `length` bytes, or the length is 0.
unsafe fn slice<'a, T>(text: *const T, length: usize) -> &'a [T] {
    if length == 0 { &[] } else { unsafe { std::slice::from_raw_parts(text, length) } }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_log(name: *const c_char, values: *const f64, count: usize, text: *const u8, length: usize) {
    let (name, values, text) = unsafe { (CStr::from_ptr(name), slice(values, count), slice(text, length)) };
    test_support::log(name.to_str().unwrap(), values, text);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_ask(name: *const c_char, values: *const f64, count: usize, _text: *const u8, _length: usize) -> i64 {
    let (name, values) = unsafe { (CStr::from_ptr(name), slice(values, count)) };
    test_support::ask(name.to_str().unwrap(), values)
}

#[unsafe(no_mangle)]
extern "C" fn notex_win_clock() -> f64 {
    test_support::clock()
}

#[unsafe(no_mangle)]
extern "C" fn notex_win_font_metric(metric: i32, size: f64) -> f64 {
    test_support::font_metric(metric, size)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_measure(utf8: i32, size: f64, text: *const u8, length: usize, positions: *mut f64) -> f64 {
    let text = unsafe { slice(text, length) };
    let positions = (!positions.is_null() && length != 0).then(|| unsafe { std::slice::from_raw_parts_mut(positions, length) });
    test_support::measure(utf8 != 0, size, text, positions)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_replace_hanja(text: *mut u16, length: usize) -> i32 {
    test_support::replace_hanja(unsafe { std::slice::from_raw_parts_mut(text, length) }).into()
}

/// Whether the original GDI surface draws.
#[unsafe(no_mangle)]
extern "C" fn notex_win_real_surfaces() -> i32 {
    test_support::session().real_surfaces.get().into()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_dropped_query(format: *const FORMATETC) -> HRESULT {
    OtherProgram.query_get_data(unsafe { &*format })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_dropped_get(format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT {
    match OtherProgram.get_data(unsafe { &*format }) {
        Ok(result) => {
            unsafe { medium.write(result) };
            0
        }
        Err(error) => error,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_win_drag_loop(allowed: u32, effect: *mut u32) -> HRESULT {
    let (result, what) = session().drag(allowed);
    unsafe { effect.write(what) };
    result
}

/// The interfaces of the original window.
struct OriginalDragCalls(HWND);

impl OriginalDragCalls {
    fn call(&self, call: i32, data: i32, keys: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        unsafe { notex_win_oracle_drag_call(self.0, call, data, keys, pt.x, pt.y, effect) }
    }
}

impl DragCalls for OriginalDragCalls {
    fn query_continue(&self, escape: bool, keys: u32) -> HRESULT {
        self.call(0, 0, keys, POINTL { x: escape.into(), y: 0 }, &mut 0)
    }
    fn feedback(&self, effect: u32) -> HRESULT {
        self.call(1, 0, effect, POINTL::default(), &mut 0)
    }
    fn enter(&self, data: i32, keys: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        self.call(2, data, keys, pt, effect)
    }
    fn over(&self, keys: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        self.call(3, 0, keys, pt, effect)
    }
    fn leave(&self) -> HRESULT {
        self.call(4, 0, 0, POINTL::default(), &mut 0)
    }
    fn drop_data(&self, data: i32, keys: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        self.call(5, data, keys, pt, effect)
    }
    fn query_dragged(&self, format: &FORMATETC) -> HRESULT {
        unsafe { notex_win_oracle_query_dragged(format) }
    }
    fn get_dragged(&self, format: &FORMATETC) -> Result<STGMEDIUM, HRESULT> {
        let mut medium = STGMEDIUM::default();
        let result = unsafe { notex_win_oracle_get_dragged(format, &mut medium) };
        if result < 0 { Err(result) } else { Ok(medium) }
    }
    fn canonical_format(&self) -> FORMATETC {
        let mut format = FORMATETC::default();
        assert_eq!(unsafe { notex_win_oracle_canonical_format(&mut format) }, 0);
        format
    }
    fn formats(&self, direction: u32, counts: &[i32]) -> HRESULT {
        unsafe { notex_win_oracle_formats(direction, counts.as_ptr(), counts.len()) }
    }
}

/// Messages of rich edit controls.
const EM_EXGETSEL: u32 = WM_USER + 52;
const EM_EXSETSEL: u32 = WM_USER + 55;

// The operations of a script.

type Change = Rc<dyn Fn(&Session)>;

#[derive(Clone)]
enum Op {
    Send(u32, usize, isize),
    /// With positions that are brought into the document. Those of a selection outside it
    /// are accepted as they are, and moving its caret by word parts then never ends.
    Within(Message, isize, isize),
    /// With text as the second parameter.
    Text(u32, usize, Vec<u8>),
    /// With room for a result of this length as the second parameter.
    Fetch(u32, usize, usize),
    EncodedFromUtf8(Vec<u8>),
    GetSel,
    ExGetSel,
    ExSetSel(i32, i32),
    /// A request of the input method, first for the size of the structure.
    Reconvert(usize),
    Key { message: u32, key: usize, l_param: isize, modifiers: Vec<i32> },
    /// At a point of the client area.
    Mouse { message: u32, keys: usize, x: i32, y: i32, modifiers: Vec<i32> },
    Wheel { message: u32, delta: i32, keys: usize, inside: bool },
    ContextMenu(Option<(i32, i32)>),
    /// Of the window, or else of its parent.
    Focus(bool),
    /// Tell the window that the focus goes to its call tip.
    FocusToCallTip,
    Place(i32, i32, i32, i32),
    Show(bool),
    Paint(Option<[i32; 4]>),
    /// On a context for the window, or else on one of another kind.
    PrintClient(bool),
    /// Handle what was posted.
    Pump,
    Timer(usize),
    Session(&'static str, Change),
    /// Where the mouse is, in the client area or else far away.
    Cursor(Option<(i32, i32)>),
    /// On the drop target, with the point in the client area.
    Drag(DragStep),
    /// What happens when something is dragged from the window, and how it ends.
    DragScript(Vec<DragStep>, HRESULT, u32),
    /// To the call tip, if it exists.
    CallTip(u32, usize, isize),
    /// Through the function and the function with a status.
    Direct(u32, usize, isize),
    /// What the application does at the next notifications of a kind.
    Reaction(i32, Vec<(u32, usize, isize)>),
    Dpi(u32, i32),
}

impl Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(message, w, l) => write!(f, "Send {message:#x}={message} {w} {l}"),
            Self::Within(message, w, l) => write!(f, "Within {} {w} {l}", message.0),
            Self::Text(message, w, text) => write!(f, "Text {message} {w} \"{}\"", text.escape_ascii()),
            Self::Fetch(message, w, size) => write!(f, "Fetch {message} {w} {size}"),
            Self::EncodedFromUtf8(text) => write!(f, "EncodedFromUtf8 \"{}\"", text.escape_ascii()),
            Self::GetSel => write!(f, "GetSel"),
            Self::ExGetSel => write!(f, "ExGetSel"),
            Self::ExSetSel(a, b) => write!(f, "ExSetSel {a} {b}"),
            Self::Reconvert(kind) => write!(f, "Reconvert {kind}"),
            Self::Key { message, key, l_param, modifiers } => write!(f, "Key {message:#x} {key:#x} {l_param:#x} {modifiers:?}"),
            Self::Mouse { message, keys, x, y, modifiers } => write!(f, "Mouse {message:#x} {keys} ({x}, {y}) {modifiers:?}"),
            Self::Wheel { message, delta, keys, inside } => write!(f, "Wheel {message:#x} {delta} {keys} {inside}"),
            Self::ContextMenu(at) => write!(f, "ContextMenu {at:?}"),
            Self::Focus(own) => write!(f, "Focus {own}"),
            Self::FocusToCallTip => write!(f, "FocusToCallTip"),
            Self::Place(x, y, width, height) => write!(f, "Place {x} {y} {width} {height}"),
            Self::Show(show) => write!(f, "Show {show}"),
            Self::Paint(rc) => write!(f, "Paint {rc:?}"),
            Self::PrintClient(same) => write!(f, "PrintClient {same}"),
            Self::Pump => write!(f, "Pump"),
            Self::Timer(id) => write!(f, "Timer {id}"),
            Self::Session(what, _) => write!(f, "Session {what}"),
            Self::Cursor(at) => write!(f, "Cursor {at:?}"),
            Self::Drag(step) => write!(f, "Drag {step:?}"),
            Self::DragScript(steps, result, effect) => write!(f, "DragScript {steps:?} {result:#x} {effect}"),
            Self::CallTip(message, w, l) => write!(f, "CallTip {message:#x} {w} {l}"),
            Self::Direct(message, w, l) => write!(f, "Direct {message} {w} {l}"),
            Self::Reaction(code, messages) => write!(f, "Reaction {code} {messages:?}"),
            Self::Dpi(dpi, scale) => write!(f, "Dpi {dpi} {scale}"),
        }
    }
}

// The application.

thread_local! {
    static REACTIONS: RefCell<Vec<(i32, Vec<(u32, usize, isize)>)>> = const { RefCell::new(Vec::new()) };
    static REACTING: Cell<bool> = const { Cell::new(false) };
}

/// Text with its terminating NUL, or of a length.
unsafe fn notification_text(scn: &NotificationData) -> Vec<u8> {
    if scn.text.is_null() {
        Vec::new()
    } else if scn.nmhdr.code == Notification::Modified {
        unsafe { slice(scn.text.cast(), scn.length as usize) }.to_vec()
    } else {
        unsafe { CStr::from_ptr(scn.text) }.to_bytes().to_vec()
    }
}

unsafe extern "system" fn application(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let session = session();
    match message {
        WM_COMMAND => {
            let from: HWND = ptr::with_exposed_provenance_mut(l_param as usize);
            session.say(format!("WM_COMMAND {} {} {}", w_param & 0xFFFF, w_param >> 16, session.window_name(from)));
            0
        }
        WM_NOTIFY => {
            let scn = unsafe { &*ptr::with_exposed_provenance::<NotificationData>(l_param as usize) };
            let mut line = format!("WM_NOTIFY {w_param} {} {} {}", session.window_name(scn.nmhdr.hwnd_from), scn.nmhdr.id_from, scn.nmhdr.code.0);
            let values = [
                scn.position as i64,
                scn.ch.into(),
                scn.modifiers.into(),
                scn.modification_type.into(),
                scn.length as i64,
                scn.lines_added as i64,
                scn.message.0.into(),
                scn.w_param as i64,
                // Text is at another address each time.
                if scn.l_param > 1 << 32 { 1 } else { scn.l_param as i64 },
                scn.line as i64,
                scn.fold_level_now.into(),
                scn.fold_level_prev.into(),
                scn.margin.into(),
                scn.list_type.into(),
                scn.x.into(),
                scn.y.into(),
                scn.token.into(),
                scn.annotation_lines_added as i64,
                scn.updated.0.into(),
                scn.list_completion_method.0.into(),
                scn.character_source.0.into(),
            ];
            write!(line, " {values:?} \"{}\"", unsafe { notification_text(scn) }.escape_ascii()).unwrap();
            session.say(line);
            if !REACTING.get() {
                let reaction = REACTIONS.with_borrow_mut(|reactions| {
                    let at = reactions.iter().position(|(code, _)| *code == scn.nmhdr.code.0)?;
                    Some(reactions.remove(at).1)
                });
                if let Some(messages) = reaction {
                    REACTING.set(true);
                    for (message, w_param, l_param) in messages {
                        let result = unsafe { SendMessageW(scn.nmhdr.hwnd_from, message, w_param, l_param) };
                        session.say(format!("reaction {message} {w_param} {l_param} = {result}"));
                    }
                    REACTING.set(false);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, w_param, l_param) },
    }
}

fn instance() -> *mut c_void {
    unsafe { GetModuleHandleW(ptr::null()) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Original,
    Port,
}

/// Not the place of the user's mouse.
const FAR_AWAY: POINT = POINT { x: -5000, y: -5000 };

const PARENT_CLASS: PCWSTR = w!("NoteXScintillaWinTestParent");

/// A window of one side with its application.
struct Bench {
    side: Side,
    session: Rc<Session>,
    parent: HWND,
    hwnd: HWND,
    direct: (*const c_void, *const c_void, isize),
    /// The greatest length of the document when the left button was pressed.
    pressed_length: Cell<isize>,
}

const fn m(message: Message) -> u32 {
    message.0 as u32
}

const fn point_param(x: i32, y: i32) -> isize {
    ((x as u16 as u32) | ((y as u16 as u32) << 16)) as i32 as isize
}

impl Bench {
    /// With the whole of the original prepared, as in a new process.
    fn new(side: Side) -> Self {
        unsafe { notex_win_oracle_prepare_again() };
        Self::registered(side)
    }

    fn registered(side: Side) -> Self {
        Self::drawing(side, false)
    }

    fn drawing(side: Side, real_surfaces: bool) -> Self {
        let session = start_session();
        session.real_surfaces.set(real_surfaces);
        REACTIONS.take();
        change_screen(|screen| screen.cursor = Some(FAR_AWAY));
        set_platform(Arc::new(Win32Platform::new(Box::new(allocate_font))));
        let class_name = match side {
            Side::Original => {
                assert_ne!(unsafe { notex_win_oracle_register_classes(instance()) }, 0, "register the original classes");
                w!("Scintilla")
            }
            Side::Port => {
                assert!(register_classes(instance(), TestServices::shared()), "register the classes of the port");
                SCINTILLA_CLASS_NAME
            }
        };
        let create = |class, style, x, y, width, height, parent, id: usize| unsafe {
            let hwnd = CreateWindowExW(0, class, w!(""), style, x, y, width, height, parent, ptr::without_provenance_mut(id), instance(), ptr::null());
            assert!(!hwnd.is_null(), "create a window: {}", std::io::Error::last_os_error());
            hwnd
        };
        let class = WNDCLASSW { lpfnWndProc: Some(application), hInstance: instance(), lpszClassName: PARENT_CLASS, ..Default::default() };
        // Fails when the class exists, which is just as well.
        unsafe { RegisterClassW(&class) };
        let parent = create(PARENT_CLASS, WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN, 50, 60, 700, 500, ptr::null_mut(), 0);
        session.name_window(parent, "parent");
        unsafe {
            // A new caret is where the last one of the thread was.
            CreateCaret(parent, ptr::null_mut(), 1, 1);
            SetCaretPos(0, 0);
            DestroyCaret();
        }
        let hwnd = create(class_name, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | WS_CLIPCHILDREN, 10, 20, 320, 200, parent, 77);
        session.name_window(hwnd, "main");
        if side == Side::Original {
            session.drag_calls.replace(Some(Rc::new(OriginalDragCalls(hwnd))));
        }
        let get = |message| unsafe { SendMessageW(hwnd, m(message), 0, 0) };
        let direct = (
            ptr::with_exposed_provenance(get(Message::GetDirectFunction) as usize),
            ptr::with_exposed_provenance(get(Message::GetDirectStatusFunction) as usize),
            get(Message::GetDirectPointer),
        );
        session.say("created".to_owned());
        Self { side, session, parent, hwnd, direct, pressed_length: Cell::new(0) }
    }

    fn send(&self, message: u32, w_param: usize, l_param: isize) -> isize {
        unsafe { SendMessageW(self.hwnd, message, w_param, l_param) }
    }

    fn ask(&self, message: Message) -> isize {
        self.session.quietly(|| self.send(m(message), 0, 0))
    }

    fn to_screen(&self, x: i32, y: i32) -> POINT {
        let mut pt = POINT { x, y };
        unsafe { ClientToScreen(self.hwnd, &mut pt) };
        pt
    }

    /// The popups of the window: the completion list and the call tip.
    fn find_popups(&self) -> [HWND; 2] {
        struct Found(Vec<HWND>);
        unsafe extern "system" fn add(hwnd: HWND, found: LPARAM) -> BOOL {
            unsafe { &mut *ptr::with_exposed_provenance_mut::<Found>(found as usize) }.0.push(hwnd);
            1
        }
        let mut found = Found(Vec::new());
        unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(add), (&raw mut found).expose_provenance() as isize) };
        let find = |names: [&str; 2]| {
            found.0.iter().copied().find(|&hwnd| {
                let mut name = [0u8; 64];
                let length = unsafe { GetClassNameA(hwnd, name.as_mut_ptr(), 64) };
                names.iter().any(|class| class.as_bytes() == &name[..length as usize])
            })
        };
        [find(["ListBoxX", "NoteXListBoxX"]), find(["CallTip", "NoteXCallTip"])].map(|hwnd| hwnd.unwrap_or_default())
    }

    fn log_state(&self) {
        let session = &self.session;
        let mut line = "state".to_owned();
        for message in [
            Message::GetLength,
            Message::GetCurrentPos,
            Message::GetAnchor,
            Message::GetFirstVisibleLine,
            Message::GetXOffset,
            Message::GetSelections,
            Message::GetStatus,
            Message::GetModify,
            Message::GetReadOnly,
            Message::GetZoom,
            Message::GetTechnology,
            Message::AutoCActive,
            Message::CallTipActive,
            Message::GetFocus,
            Message::GetMouseDownCaptures,
        ] {
            write!(line, " {}", self.ask(message)).unwrap();
        }
        for selection in 0..self.ask(Message::GetSelections).min(40) as usize {
            line.push_str(" sel");
            for message in [
                Message::GetSelectionNAnchor,
                Message::GetSelectionNAnchorVirtualSpace,
                Message::GetSelectionNCaret,
                Message::GetSelectionNCaretVirtualSpace,
            ] {
                write!(line, " {}", session.quietly(|| self.send(m(message), selection, 0))).unwrap();
            }
        }
        let length = self.ask(Message::GetLength) as usize;
        let mut text = vec![0u8; length + 1];
        session.quietly(|| self.send(m(Message::GetText), length + 1, text.as_mut_ptr().expose_provenance() as isize));
        let hash = text.iter().fold(2_166_136_261_u32, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619));
        write!(line, " {hash:x}").unwrap();
        unsafe {
            for bar in [SB_VERT, SB_HORZ] {
                let mut si = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
                GetScrollInfo(self.hwnd, bar, &mut si);
                write!(line, " bar {} {} {} {}", si.nMin, si.nMax, si.nPage, si.nPos).unwrap();
            }
            write!(line, " focus {} capture {}", session.window_name(GetFocus()), session.window_name(GetCapture())).unwrap();
            let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            GetGUIThreadInfo(GetCurrentThreadId(), &mut info);
            let rc = info.rcCaret;
            write!(line, " caret {} {} {} {} {} {}", session.window_name(info.hwndCaret), info.flags, rc.left, rc.top, rc.right, rc.bottom).unwrap();
            let mut rc = RECT::default();
            let update = GetUpdateRect(self.hwnd, &mut rc, 0);
            write!(line, " update {update} {} {} {} {}", rc.left, rc.top, rc.right, rc.bottom).unwrap();
            write!(line, " style {:x} id {}", GetWindowLongW(self.hwnd, GWL_STYLE), GetDlgCtrlID(self.hwnd)).unwrap();
            for (hwnd, name) in self.find_popups().into_iter().zip(["list", "tip"]) {
                if !hwnd.is_null() {
                    if session.window_name(hwnd) != name {
                        session.name_window(hwnd, name);
                    }
                    let mut rc = RECT::default();
                    GetWindowRect(hwnd, &mut rc);
                    write!(line, " {name} {} {} {} {} {}", IsWindowVisible(hwnd), rc.left, rc.top, rc.right, rc.bottom).unwrap();
                }
            }
        }
        write!(line, " timers {:?}", session.timers.borrow()).unwrap();
        let targets = match self.side {
            Side::Original => unsafe { notex_win_oracle_live_targets() },
            Side::Port => session.live_targets.get(),
        };
        write!(line, " targets {targets}").unwrap();
        for (format, bytes) in session.clipboard_contents() {
            write!(line, " {format}=\"{}\"", bytes.escape_ascii()).unwrap();
        }
        session.say(line);
    }

    fn request_reconversion(&self, request: usize) -> isize {
        let size = self.send(WM_IME_REQUEST, request, 0);
        self.session.say(format!("size {size}"));
        if size <= 0 {
            return size;
        }
        let mut buffer = vec![0x5555_5555_u32; size as usize / 4 + 2];
        let rc = buffer.as_mut_ptr().cast::<RECONVERTSTRING>();
        unsafe { (*rc).dwSize = size as u32 };
        let result = self.send(WM_IME_REQUEST, request, rc.expose_provenance() as isize);
        if result > 0 {
            self.session.say(format!("reconvert {}", reconvert_fields(unsafe { &*rc })));
        }
        // Nothing after the end
        assert_eq!(buffer[(size as usize).div_ceil(4)..].iter().filter(|&&unit| unit != 0x5555_5555).count(), 0);
        result
    }

    fn print_client(&self, same_kind: bool) -> isize {
        unsafe {
            let hdc = if same_kind { GetDC(self.parent) } else { CreateCompatibleDC(ptr::null_mut()) };
            let result = self.send(WM_PRINTCLIENT, hdc.expose_provenance(), PRF_CLIENT as isize);
            if same_kind { ReleaseDC(self.parent, hdc) } else { DeleteDC(hdc) };
            result
        }
    }

    /// The point of a step in the client area becomes one of the screen.
    fn step_on_screen(&self, step: DragStep) -> DragStep {
        match step {
            DragStep::Enter { own, keys, x, y } => {
                let pt = self.to_screen(x, y);
                DragStep::Enter { own, keys, x: pt.x, y: pt.y }
            }
            DragStep::Over { keys, x, y } => {
                let pt = self.to_screen(x, y);
                DragStep::Over { keys, x: pt.x, y: pt.y }
            }
            DragStep::Drop { own, keys, x, y } => {
                let pt = self.to_screen(x, y);
                DragStep::Drop { own, keys, x: pt.x, y: pt.y }
            }
            other => other,
        }
    }

    /// A rectangular selection with ranges that were added by themselves loses them when the
    /// styles are refreshed. When a notification of typing does that, the original goes on
    /// with pointers to the removed ranges, so let it happen now.
    fn settle_selection(&self) {
        const RECTANGLE: isize = 1;
        const THIN: isize = 3;
        if self.ask(Message::GetSelections) > 1 && matches!(self.ask(Message::GetSelectionMode), RECTANGLE | THIN) {
            self.ask(Message::TextHeight);
        }
    }

    /// A double click extends the selection from where a click was, maybe not the last one.
    /// When that is outside a DBCS document by now, the original looks for the start of a
    /// word for ever, so let this be a first click.
    fn forget_first_click(&self) {
        let length = self.ask(Message::GetLength);
        let longest = self.pressed_length.get().max(length);
        self.pressed_length.set(longest);
        if length < longest && !matches!(self.ask(Message::GetCodePage), 0 | 65001) {
            self.session.message_time.set(self.session.message_time.get() + 5000);
        }
    }

    fn with_keys(&self, modifiers: &[i32], action: impl FnOnce() -> isize) -> isize {
        self.session.keys.replace(modifiers.to_vec());
        let result = action();
        self.session.keys.take();
        result
    }

    fn run(&self, op: &Op) -> isize {
        let session = &self.session;
        match op {
            Op::Send(message, w_param, l_param) => {
                if matches!(*message, WM_IME_COMPOSITION | WM_IME_KEYDOWN) {
                    // Where the original places the window of candidates, one argument of a
                    // call refreshes the styles and another is the height of a line. Which
                    // is first is up to the compiler.
                    self.ask(Message::TextHeight);
                }
                self.send(*message, *w_param, *l_param)
            }
            Op::Within(message, first, second) => {
                let length = self.ask(Message::GetLength);
                self.send(m(*message), (*first).min(length) as usize, (*second).min(length))
            }
            Op::Text(message, w_param, text) => {
                let text = [&text[..], &[0]].concat();
                self.send(*message, *w_param, text.as_ptr().expose_provenance() as isize)
            }
            Op::Fetch(message, w_param, size) => {
                // Aligned for UTF-16
                let mut buffer = vec![0xABAB_u16; size / 2 + 8];
                let result = self.send(*message, *w_param, buffer.as_mut_ptr().expose_provenance() as isize);
                let bytes: Vec<u8> = buffer.iter().flat_map(|unit| unit.to_le_bytes()).collect();
                if *message == WM_GETTEXT {
                    // The original may write text without its NUL and fail after that.
                    let written = if result == 0 { 0 } else { result as usize * 2 + 2 };
                    session.line("fetched", &[], &bytes[..written]);
                    session.line("behind it", &[], &bytes[*size..]);
                } else {
                    session.line("fetched", &[], &bytes);
                }
                result
            }
            Op::EncodedFromUtf8(text) => {
                let text = [&text[..], &[0]].concat();
                let mut buffer = vec![0xCDu8; text.len() * 4 + 4];
                let address = text.as_ptr().expose_provenance();
                let length = self.send(m(Message::EncodedFromUTF8), address, 0);
                let result = self.send(m(Message::EncodedFromUTF8), address, buffer.as_mut_ptr().expose_provenance() as isize);
                session.line("encoded", &[length as f64], &buffer);
                result
            }
            Op::GetSel => {
                let (mut start, mut end) = (0x1111_1111u32, 0x2222_2222u32);
                let result = self.send(EM_GETSEL, (&raw mut start).expose_provenance(), (&raw mut end).expose_provenance() as isize);
                session.say(format!("selection {start} {end} {}", self.send(EM_GETSEL, 0, 0)));
                result
            }
            Op::ExGetSel => {
                let mut range = [0x1111_1111_i32; 2];
                let result = self.send(EM_EXGETSEL, 0, range.as_mut_ptr().expose_provenance() as isize);
                session.say(format!("range {range:?}"));
                result
            }
            Op::ExSetSel(min, max) => {
                let range = [*min, *max];
                self.send(EM_EXSETSEL, 0, range.as_ptr().expose_provenance() as isize)
            }
            Op::Reconvert(request) => self.request_reconversion(*request),
            Op::Key { message, key, l_param, modifiers } => self.with_keys(modifiers, || self.send(*message, *key, *l_param)),
            Op::Mouse { message, keys, x, y, modifiers } => {
                if *message == WM_LBUTTONDOWN {
                    self.forget_first_click();
                }
                self.with_keys(modifiers, || self.send(*message, *keys, point_param(*x, *y)))
            }
            Op::Wheel { message, delta, keys, inside } => {
                let pt = if *inside { self.to_screen(30, 30) } else { POINT { x: 5, y: 5 } };
                self.send(*message, *keys | ((*delta as u16 as usize) << 16), point_param(pt.x, pt.y))
            }
            Op::ContextMenu(at) => {
                let l_param = at.map_or(point_param(-1, -1), |(x, y)| {
                    let pt = self.to_screen(x, y);
                    point_param(pt.x, pt.y)
                });
                self.send(WM_CONTEXTMENU, 0, l_param)
            }
            Op::Focus(own) => {
                unsafe { SetFocus(if *own { self.hwnd } else { self.parent }) };
                0
            }
            Op::FocusToCallTip => {
                let [_, call_tip] = self.find_popups();
                self.send(WM_KILLFOCUS, call_tip.expose_provenance(), 0)
            }
            Op::Place(x, y, width, height) => {
                unsafe { SetWindowPos(self.hwnd, ptr::null_mut(), *x, *y, *width, *height, SWP_NOZORDER | SWP_NOACTIVATE) as isize }
            }
            Op::Show(show) => unsafe { ShowWindow(self.hwnd, if *show { SW_SHOWNA } else { SW_HIDE }) as isize },
            Op::Paint(area) => {
                let rc = area.map(|[left, top, right, bottom]| RECT { left, top, right, bottom });
                unsafe {
                    InvalidateRect(self.hwnd, rc.as_ref().map_or(ptr::null(), |rc| rc), 0);
                    UpdateWindow(self.hwnd) as isize
                }
            }
            Op::PrintClient(same_kind) => self.print_client(*same_kind),
            Op::Pump => self.pump(),
            Op::Timer(id) => {
                if !session.timers.borrow().contains_key(id) {
                    return -1;
                }
                self.send(WM_TIMER, *id, 0)
            }
            Op::Session(_, change) => {
                change(session);
                0
            }
            Op::Cursor(at) => {
                let cursor = at.map_or(FAR_AWAY, |(x, y)| self.to_screen(x, y));
                change_screen(|screen| screen.cursor = Some(cursor));
                0
            }
            Op::Drag(step) => {
                let calls = session.drag_calls.borrow().clone().unwrap();
                test_support::run_drag_step(session, &*calls, self.step_on_screen(*step));
                0
            }
            Op::DragScript(steps, result, effect) => {
                session.drag_steps.replace(steps.iter().map(|&step| self.step_on_screen(step)).collect());
                session.drag_result.set((*result, *effect));
                0
            }
            Op::CallTip(message, w_param, l_param) => {
                let tip = self.find_popups()[1];
                if tip.is_null() {
                    return -1;
                }
                unsafe { SendMessageW(tip, *message, *w_param, *l_param) }
            }
            Op::Direct(message, w_param, l_param) => self.call_directly(*message, *w_param, *l_param),
            Op::Reaction(code, messages) => {
                REACTIONS.with_borrow_mut(|reactions| reactions.push((*code, messages.clone())));
                0
            }
            Op::Dpi(dpi, scale) => {
                match self.side {
                    Side::Original => unsafe { notex_win_oracle_override_dpi(*dpi, *scale) },
                    Side::Port => {
                        override_dpi(DpiOverride { window_dpi: *dpi, scale_percent: *scale, missing: 0 });
                    }
                }
                0
            }
        }
    }

    fn call_directly(&self, message: u32, w_param: usize, l_param: isize) -> isize {
        type Function = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;
        type StatusFunction = unsafe extern "system" fn(isize, u32, usize, isize, *mut i32) -> isize;
        let mut status = -1;
        unsafe {
            let function = std::mem::transmute::<*const c_void, Function>(self.direct.0);
            let status_function = std::mem::transmute::<*const c_void, StatusFunction>(self.direct.1);
            let first = function(self.direct.2, message, w_param, l_param);
            let second = status_function(self.direct.2, message, w_param, l_param, &mut status);
            self.session.say(format!("direct {first} {second} {status}"));
        }
        0
    }

    fn pump(&self) -> isize {
        let mut msg = MSG::default();
        let mut count = 0;
        unsafe {
            while count < 200 && PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if (WM_DWMCOMPOSITIONCHANGED..=WM_DWMWINDOWMAXIMIZEDCHANGE).contains(&msg.message) {
                    // Comes when the window manager has time
                    continue;
                }
                self.session.say(format!("posted {} {:#x} {} {}", self.session.window_name(msg.hwnd), msg.message, msg.wParam, msg.lParam));
                DispatchMessageW(&msg);
                count += 1;
            }
        }
        count
    }

    fn finish(self) -> Vec<String> {
        REACTIONS.take();
        unsafe {
            DestroyWindow(self.hwnd);
            self.session.say("destroyed".to_owned());
            DestroyWindow(self.parent);
        }
        self.session.say(format!("timers left {:?}", self.session.timers.borrow()));
        self.pump();
        let released = match self.side {
            Side::Original => unsafe { notex_win_oracle_release_resources() != 0 },
            Side::Port => release_resources(false),
        };
        assert!(released, "{:?}: the window classes are in use", self.side);
        let targets = match self.side {
            Side::Original => unsafe { notex_win_oracle_live_targets() },
            Side::Port => self.session.live_targets.get(),
        };
        assert_eq!(targets, 0, "{:?}: render targets left", self.side);
        change_screen(|screen| *screen = FakeScreen::default());
        let log = self.session.take_log();
        end_session();
        log
    }
}

fn run(side: Side, ops: &[Op]) -> Vec<String> {
    let bench = Bench::new(side);
    bench.log_state();
    // To find what ends the process
    let trace = std::env::var_os("NOTEX_WIN_ORACLE_TRACE").is_some();
    for (i, op) in ops.iter().enumerate() {
        if trace {
            eprintln!("{side:?} {i} {op:?}");
        }
        bench.settle_selection();
        bench.session.say(format!("== {i} {op:?}"));
        let result = bench.run(op);
        bench.session.say(format!("= {result}"));
        bench.log_state();
    }
    bench.finish()
}

/// Run a script on both sides. Returns the log.
fn compare(name: &str, ops: &[Op]) -> Vec<String> {
    let original = run(Side::Original, ops);
    let port = run(Side::Port, ops);
    if original == port {
        return original;
    }
    let at = original.iter().zip(&port).position(|(a, b)| a != b).unwrap_or(original.len().min(port.len()));
    let operation = original[..at].iter().rev().find(|line| line.starts_with("== ")).map_or("the creation", |line| line);
    let mut report = format!("{name}: the logs differ at line {at}, in {operation}\n");
    let from = at.saturating_sub(40);
    for line in &original[from..at] {
        writeln!(report, "    {line}").unwrap();
    }
    for (side, log) in [("original", &original), ("port", &port)] {
        for line in log.iter().skip(at).take(6) {
            writeln!(report, "{side:8} {line}").unwrap();
        }
    }
    panic!("{report}");
}

/// Run a test with windows that nobody sees, without an input method.
fn on_bench(test: impl FnOnce() + Send + 'static) {
    on_private_desktop(|| {
        assert_ne!(unsafe { ImmDisableIME(0) }, 0, "switch the input method off");
        test();
    });
}

#[path = "sci_scintilla_win_scripts.rs"]
mod scripts;

#[path = "sci_surface_gdi_window_reference.rs"]
mod surface_gdi_window;
