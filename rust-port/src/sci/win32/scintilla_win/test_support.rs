//! A session for tests of the editor window in place of the user's: a keyboard, an input
//! method, a clipboard, timers, settings, OLE with a Hanja dictionary, and stand-ins for
//! the Direct2D that `seam` leaves out. A test decides what they answer (`Session`) and
//! reads what was done to them from one log.
//!
//! The original C++ window of the differential test calls the same functions
//! (`tests/sci_scintilla_win_oracle_reference.rs`), so whatever is logged here is compared.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{c_void, CStr};
use std::fmt::Write;
use std::mem::ManuallyDrop;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use windows::Win32::Foundation::{HGLOBAL, POINTL};
use windows::Win32::System::Com::{
    IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, FORMATETC, STGMEDIUM, STGMEDIUM_0,
};
use windows::Win32::System::Ole::{IDropSource, IDropTarget, DROPEFFECT};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows_core::{implement, Interface, Ref, BSTR, HRESULT};
use windows_sys::core::{BOOL, PCWSTR, PSTR};
use windows_sys::Win32::Foundation::{
    GlobalFree, SysAllocStringLen, COLORREF, DV_E_FORMATETC, E_FAIL, E_NOTIMPL, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, S_FALSE, S_OK, WAIT_OBJECT_0,
    WAIT_TIMEOUT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, HDC, HFONT, HMONITOR, LOGFONTW};
use windows_sys::Win32::System::Com::TYMED_HGLOBAL;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::UI::Input::Ime::{
    CANDIDATEFORM, COMPOSITIONFORM, GCS_COMPATTR, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC, RECONVERTSTRING,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{HKL, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::seam::{
    DragAndDrop, DrawResult, HanjaDictionary, PlatformServices, RenderTarget, RenderTargets, TargetRequest, WindowTargetProperties,
};
use super::system::System;
use crate::sci::geometry::{ColourRGBA, ColourStop, Fill, FillStroke, Interval, PRectangle, Point, Stroke, XYPosition};
use crate::sci::scintilla_types::{CharacterSet, Supports, Technology};
use crate::sci::surface::{Ends, Font, FontParameters, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceId, SurfaceMode, WindowId};
use crate::sci::win32::cursor::CursorHelper;
use crate::sci::win32::hanja::{IHanjaDic, IHanjaDic_Impl, ImeHanjaDictionary};
use crate::sci::win32::ole::OleDragAndDrop;
use crate::sci::win32::surface_d2d::targets::WindowTargets;
use crate::sci::win32::surfaces::{self, Win32Surfaces};
use crate::sci::win32::{font_win, DcTarget, FontWin, SurfaceFactory};

/// What the input method says about a composition.
#[derive(Debug, Clone, Default)]
pub struct Composition {
    pub text: Vec<u16>,
    pub result: Vec<u16>,
    pub attributes: Vec<u8>,
    pub caret: i32,
    /// Instead of every length.
    pub error: Option<i32>,
}

/// What happens while something is dragged.
#[derive(Debug, Clone, Copy)]
pub enum DragStep {
    QueryContinue { escape: bool, keys: u32 },
    Feedback(u32),
    Enter { own: bool, keys: u32, x: i32, y: i32 },
    Over { keys: u32, x: i32, y: i32 },
    Leave,
    Drop { own: bool, keys: u32, x: i32, y: i32 },
    /// A format, aspect, index and medium.
    Query(u16, u32, i32, u32),
    Get(u16, u32, i32, u32),
    /// A direction, and numbers of formats to take.
    Formats(u32, &'static [i32]),
}

/// Everything a window can ask about or do to the user's session.
#[derive(Default)]
pub struct Session {
    log: RefCell<Vec<String>>,
    quiet: Cell<bool>,
    names: RefCell<Vec<(usize, &'static str)>>,
    /// Results of calls by their name, each used once. Others succeed.
    pub answers: RefCell<Vec<(&'static str, i64)>>,

    pub keys: RefCell<Vec<i32>>,
    /// Of the keyboard's language; 0 when Windows does not know it.
    pub keyboard_code_page: Cell<u32>,

    pub composition: RefCell<Composition>,
    pub no_input_context: Cell<bool>,
    /// What the input method makes of the target of a reconversion: length and offset.
    pub reconvert_target: Cell<Option<(u32, u32)>>,
    /// What choosing a Hanja writes.
    pub escape_text: RefCell<Vec<u16>>,

    formats: RefCell<Vec<String>>,
    clipboard: RefCell<BTreeMap<u32, usize>>,

    pub timers: RefCell<BTreeMap<usize, u32>>,
    pub ticks: Cell<u32>,
    pub message_time: Cell<i32>,
    pub input_waits: Cell<bool>,
    /// Seconds, and how much each look at the clock takes.
    pub clock: Cell<f64>,
    pub clock_step: Cell<f64>,

    pub wheel_lines: Cell<u32>,
    pub wheel_chars: Cell<u32>,
    pub mouse_vanishes: Cell<bool>,
    pub contrast: Cell<u32>,
    pub blink_time: Cell<u32>,

    pub dropped_text: RefCell<Option<Vec<u16>>>,
    pub dropped_rectangular: Cell<bool>,
    pub drag_steps: RefCell<Vec<DragStep>>,
    pub drag_result: Cell<(i32, u32)>,
    /// Runs once after the steps while something is dragged.
    pub drag_watch: RefCell<Option<Box<dyn FnOnce()>>>,
    /// What the window under test registered, and what is dragged from it now.
    pub drop_target: RefCell<Option<IDropTarget>>,
    pub dragged: RefCell<Option<(IDataObject, IDropSource)>>,

    pub live_dictionaries: Cell<i32>,

    pub live_targets: Cell<i32>,

    /// Whether GDI and Direct2D draw, and not surfaces that write their calls into the log.
    pub real_surfaces: Cell<bool>,
}

thread_local! {
    static SESSION: RefCell<Rc<Session>> = RefCell::default();
}

/// The session of this thread.
pub fn session() -> Rc<Session> {
    SESSION.with_borrow(Rc::clone)
}

/// A new session for this thread, which the Rust window uses from now on.
pub fn start_session() -> Rc<Session> {
    let session = Rc::new(Session::default());
    session.clock_step.set(1.0 / 1024.0);
    session.wheel_lines.set(3);
    session.wheel_chars.set(3);
    session.contrast.set(1400);
    session.blink_time.set(530);
    session.keyboard_code_page.set(1252);
    session.ticks.set(100_000);
    SESSION.set(Rc::clone(&session));
    super::system::replace_system(Some(Rc::clone(&session) as Rc<dyn System>));
    crate::sci::elapsed_period::set_clock(Some(clock));
    session
}

pub fn end_session() {
    super::system::replace_system(None);
    crate::sci::elapsed_period::set_clock(None);
    SESSION.take().forget_clipboard();
}

/// Every look at the clock takes some time.
pub fn clock() -> f64 {
    let session = session();
    let now = session.clock.get();
    session.clock.set(now + session.clock_step.get());
    now
}

/// A line of the log: a name, numbers and text.
pub fn log(name: &str, values: &[f64], text: &[u8]) {
    session().line(name, values, text);
}

/// The same, and the result that the test gives to this call, 0 by default.
pub fn ask(name: &str, values: &[f64]) -> i64 {
    let session = session();
    let mut answers = session.answers.borrow_mut();
    let answer = answers.iter().position(|(call, _)| *call == name).map_or(0, |at| answers.remove(at).1);
    drop(answers);
    session.line(name, values, &[]);
    answer
}

/// The bytes of global memory.
pub fn memory_bytes(memory: HANDLE) -> Vec<u8> {
    if memory.is_null() {
        return Vec::new();
    }
    unsafe {
        let size = GlobalSize(memory);
        let data = GlobalLock(memory).cast::<u8>();
        let bytes = if data.is_null() { Vec::new() } else { std::slice::from_raw_parts(data, size).to_vec() };
        GlobalUnlock(memory);
        bytes
    }
}

pub fn global_memory(bytes: &[u8]) -> HANDLE {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let data = GlobalLock(memory).cast::<u8>();
        assert!(!data.is_null());
        ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
        GlobalUnlock(memory);
        memory
    }
}

/// What `GetCursorPos` answers, which `win32::test_support::change_screen` can change.
pub fn cursor_pos() -> Option<POINT> {
    crate::sci::win32::screen::try_cursor_pos()
}

/// UTF-16 text with a terminating NUL, as bytes.
pub fn wide_bytes(text: &[u16]) -> Vec<u8> {
    text.iter().chain(&[0]).flat_map(|unit| unit.to_le_bytes()).collect()
}

impl Session {
    pub fn line(&self, name: &str, values: &[f64], text: &[u8]) {
        if self.quiet.get() {
            return;
        }
        let mut line = name.to_owned();
        for value in values {
            write!(line, " {value}").unwrap();
        }
        if !text.is_empty() {
            write!(line, " \"{}\"", text.escape_ascii()).unwrap();
        }
        self.log.borrow_mut().push(line);
    }

    pub fn say(&self, line: String) {
        if !self.quiet.get() {
            self.log.borrow_mut().push(line);
        }
    }

    pub fn take_log(&self) -> Vec<String> {
        self.log.take()
    }

    /// Log nothing while `action` runs.
    pub fn quietly<T>(&self, action: impl FnOnce() -> T) -> T {
        let before = self.quiet.replace(true);
        let result = action();
        self.quiet.set(before);
        result
    }

    /// What a window is called in the log.
    pub fn name_window(&self, hwnd: HWND, name: &'static str) {
        self.names.borrow_mut().push((hwnd.addr(), name));
    }

    pub fn window_name(&self, hwnd: HWND) -> &'static str {
        if hwnd.is_null() {
            return "none";
        }
        self.names.borrow().iter().rev().find(|(window, _)| *window == hwnd.addr()).map_or("other", |(_, name)| name)
    }

    /// The name of a clipboard format.
    fn format_name(&self, format: u32) -> String {
        if format == u32::from(CF_UNICODETEXT) {
            return "text".to_owned();
        }
        self.formats.borrow().get(format.wrapping_sub(0xC000) as usize).cloned().unwrap_or_else(|| format.to_string())
    }

    /// The number of a registered format.
    pub fn format(&self, name: &str) -> u32 {
        let mut formats = self.formats.borrow_mut();
        let at = formats.iter().position(|format| format == name).unwrap_or_else(|| {
            formats.push(name.to_owned());
            formats.len() - 1
        });
        0xC000 + at as u32
    }

    /// Put data on the clipboard as another program would.
    pub fn put(&self, format: u32, bytes: &[u8]) {
        let memory = if bytes.is_empty() { 0 } else { global_memory(bytes).expose_provenance() };
        let old = self.clipboard.borrow_mut().insert(format, memory);
        Self::free(old);
    }

    fn free(memory: Option<usize>) {
        if let Some(memory) = memory.filter(|&memory| memory != 0) {
            unsafe { GlobalFree(ptr::with_exposed_provenance_mut(memory)) };
        }
    }

    pub fn forget_clipboard(&self) {
        self.clipboard.take().into_values().for_each(|memory| Self::free(Some(memory)));
    }

    /// The formats on the clipboard with their data.
    pub fn clipboard_contents(&self) -> Vec<(String, Vec<u8>)> {
        self.clipboard
            .borrow()
            .iter()
            .map(|(&format, &memory)| (self.format_name(format), memory_bytes(ptr::with_exposed_provenance_mut(memory))))
            .collect()
    }

    fn cursor_name(cursor: HCURSOR) -> &'static str {
        if cursor.is_null() {
            return "none";
        }
        [(IDC_ARROW, "arrow"), (IDC_IBEAM, "ibeam"), (IDC_HAND, "hand"), (IDC_UPARROW, "up"), (IDC_WAIT, "wait"), (IDC_SIZENS, "ns"), (IDC_SIZEWE, "we")]
            .into_iter()
            .find(|&(id, _)| unsafe { LoadCursorW(ptr::null_mut(), id) } == cursor)
            .map_or("own", |(_, name)| name)
    }
}

/// One step of dragging, as OLE takes it, with its results in the log.
pub fn run_drag_step(session: &Session, step: DragStep) {
    let target = || session.drop_target.borrow().clone().expect("a registered window");
    let data = || session.dragged.borrow().clone().expect("something dragged").0;
    let source = || session.dragged.borrow().clone().expect("something dragged").1;
    let data_of = |own: bool| if own { data() } else { OtherProgram.into() };
    let code = |result: windows_core::Result<()>| result.map_or_else(|error| error.code(), |()| HRESULT(S_OK));
    let mut effect = DROPEFFECT(99);
    let mut format_parts = Vec::new();
    let mut get = Vec::new();
    let format = |(format, aspect, index, medium): (u16, u32, i32, u32)| FORMATETC {
        // A number below 10 stands for a registered format.
        cfFormat: if format < 10 { session.format("MSDEVColumnSelect") as u16 } else { format },
        ptd: ptr::null_mut(),
        dwAspect: aspect,
        lindex: index,
        tymed: medium,
    };
    // SAFETY: the interfaces exist, and so does what they are given.
    let result = unsafe {
        match step {
            DragStep::QueryContinue { escape, keys } => source().QueryContinueDrag(escape, MODIFIERKEYS_FLAGS(keys)),
            DragStep::Feedback(effect) => source().GiveFeedback(DROPEFFECT(effect)),
            DragStep::Enter { own, keys, x, y } => code(target().DragEnter(&data_of(own), MODIFIERKEYS_FLAGS(keys), POINTL { x, y }, &mut effect)),
            DragStep::Over { keys, x, y } => code(target().DragOver(MODIFIERKEYS_FLAGS(keys), POINTL { x, y }, &mut effect)),
            DragStep::Leave => code(target().DragLeave()),
            DragStep::Drop { own, keys, x, y } => code(target().Drop(&data_of(own), MODIFIERKEYS_FLAGS(keys), POINTL { x, y }, &mut effect)),
            DragStep::Query(clip_format, aspect, index, medium) => data().QueryGetData(&format((clip_format, aspect, index, medium))),
            DragStep::Get(clip_format, aspect, index, medium) => match data().GetData(&format((clip_format, aspect, index, medium))) {
                Ok(medium) => {
                    let memory = medium.u.hGlobal.0;
                    get = memory_bytes(memory);
                    assert!(medium.pUnkForRelease.is_none());
                    GlobalFree(memory);
                    HRESULT(medium.tymed as i32)
                }
                Err(error) => error.code(),
            },
            DragStep::Formats(direction, counts) => {
                let mut canonical = FORMATETC::default();
                assert_eq!(data().GetCanonicalFormatEtc(ptr::null(), &mut canonical), HRESULT(S_OK));
                format_parts = vec![canonical.cfFormat.into(), canonical.dwAspect.into(), canonical.lindex.into(), canonical.tymed.into()];
                match data().EnumFormatEtc(direction) {
                    Ok(formats) => {
                        take_formats(formats, counts);
                        HRESULT(S_OK)
                    }
                    Err(error) => error.code(),
                }
            }
        }
    };
    let values: Vec<f64> = [f64::from(result.0), f64::from(effect.0)].into_iter().chain(format_parts).collect();
    session.line(&format!("{step:?} ="), &values, &get);
}

/// As many formats as each of `counts` says; 0 starts again and a negative number skips. A
/// copy goes on after each.
unsafe fn take_formats(mut formats: IEnumFORMATETC, counts: &[i32]) {
    for &count in counts {
        unsafe {
            match count {
                ..0 => formats.Skip(count.unsigned_abs()).unwrap(),
                0 => formats.Reset().unwrap(),
                _ => {
                    let mut results = vec![FORMATETC::default(); count as usize];
                    let mut fetched = 99;
                    let result = formats.Next(&mut results, Some(&mut fetched));
                    log("Next", &[result.0.into(), fetched.into()], &[]);
                    for format in &results[..fetched as usize] {
                        log("Format", &[format.cfFormat.into(), format.dwAspect.into(), format.lindex.into(), format.tymed.into()], &[]);
                    }
                }
            }
            formats = formats.Clone().unwrap();
        }
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref, reason = "as the functions of Windows that these replace")]
impl System for Session {
    unsafe fn get_key_state(&self, key: i32) -> i16 {
        if self.keys.borrow().contains(&key) { -128 } else { 0 }
    }

    unsafe fn get_keyboard_layout(&self, _thread: u32) -> HKL {
        ptr::without_provenance_mut(0x0412_0412)
    }

    unsafe fn get_locale_info_a(&self, locale: u32, kind: u32, data: PSTR, length: i32) -> i32 {
        self.say(format!("GetLocaleInfo {locale:#x} {kind:#x} {length}"));
        let code_page = self.keyboard_code_page.get();
        if code_page == 0 {
            return 0;
        }
        let text = format!("{code_page}\0");
        unsafe { ptr::copy_nonoverlapping(text.as_ptr(), data, text.len()) };
        text.len() as i32
    }

    unsafe fn imm_get_context(&self, hwnd: HWND) -> HIMC {
        self.say(format!("ImmGetContext {}", self.window_name(hwnd)));
        if self.no_input_context.get() { ptr::null_mut() } else { ptr::without_provenance_mut(0x1CC) }
    }

    unsafe fn imm_release_context(&self, _hwnd: HWND, _himc: HIMC) -> BOOL {
        self.say("ImmReleaseContext".to_owned());
        1
    }

    unsafe fn imm_get_composition_string(&self, _himc: HIMC, index: u32, buffer: *mut c_void, length: u32) -> i32 {
        let composition = self.composition.borrow();
        // The original passes the error for the length on as the size of no buffer.
        self.say(format!("ImmGetCompositionString {index:#x} {}", length.cast_signed().max(0)));
        if let Some(error) = composition.error {
            return error;
        }
        let units = |text: &[u16]| -> Vec<u8> { text.iter().flat_map(|unit| unit.to_le_bytes()).collect() };
        let bytes = match index {
            GCS_CURSORPOS => return composition.caret,
            GCS_COMPSTR => units(&composition.text),
            GCS_RESULTSTR => units(&composition.result),
            GCS_COMPATTR => composition.attributes.clone(),
            _ => Vec::new(),
        };
        if buffer.is_null() || length == 0 {
            return bytes.len() as i32;
        }
        let copied = bytes.len().min(length as usize);
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast(), copied) };
        copied as i32
    }

    unsafe fn imm_set_composition_string(&self, _himc: HIMC, index: u32, comp: *const c_void, comp_length: u32, _read: *const c_void, _read_length: u32) -> BOOL {
        let rc = comp.cast::<RECONVERTSTRING>().cast_mut();
        let reconvert = unsafe { &mut *rc };
        self.say(format!("ImmSetCompositionString {index} {comp_length} {}", reconvert_fields(reconvert)));
        if let Some((length, offset)) = self.reconvert_target.get() {
            reconvert.dwTargetStrLen = length;
            reconvert.dwTargetStrOffset = offset;
        }
        (ask("QueryReconvert", &[]) == 0).into()
    }

    unsafe fn imm_set_composition_window(&self, _himc: HIMC, form: *const COMPOSITIONFORM) -> BOOL {
        let form = unsafe { &*form };
        self.say(format!("ImmSetCompositionWindow {} {} {}", form.dwStyle, form.ptCurrentPos.x, form.ptCurrentPos.y));
        1
    }

    unsafe fn imm_set_candidate_window(&self, _himc: HIMC, form: *const CANDIDATEFORM) -> BOOL {
        let CANDIDATEFORM { dwIndex, dwStyle, ptCurrentPos: pt, rcArea: rc } = unsafe { *form };
        self.say(format!("ImmSetCandidateWindow {dwIndex} {dwStyle} {} {} {} {} {} {}", pt.x, pt.y, rc.left, rc.top, rc.right, rc.bottom));
        1
    }

    unsafe fn imm_set_composition_font(&self, _himc: HIMC, font: *const LOGFONTW) -> BOOL {
        let lf = unsafe { &*font };
        self.say(format!(
            "ImmSetCompositionFont {} {} {} {} {:?}",
            lf.lfHeight,
            lf.lfWeight,
            lf.lfItalic,
            lf.lfCharSet,
            String::from_utf16_lossy(&lf.lfFaceName).trim_end_matches('\0')
        ));
        1
    }

    unsafe fn imm_notify_ime(&self, _himc: HIMC, action: u32, index: u32, value: u32) -> BOOL {
        self.say(format!("ImmNotifyIME {action} {index} {value}"));
        1
    }

    unsafe fn imm_escape(&self, _hkl: HKL, _himc: HIMC, escape: u32, data: *mut c_void) -> LRESULT {
        // The editor has room for four units.
        let text = unsafe { std::slice::from_raw_parts_mut(data.cast::<u16>(), 4) };
        self.say(format!("ImmEscape {escape:#x} {text:x?}"));
        let written = self.escape_text.borrow();
        text[..written.len()].copy_from_slice(&written);
        LRESULT::from(ask("ImmEscape", &[]) == 0)
    }

    unsafe fn register_clipboard_format(&self, name: PCWSTR) -> u32 {
        let mut units = Vec::new();
        while let unit @ 1.. = unsafe { *name.add(units.len()) } {
            units.push(unit);
        }
        self.format(&String::from_utf16_lossy(&units))
    }

    unsafe fn is_clipboard_format_available(&self, format: u32) -> BOOL {
        self.clipboard.borrow().contains_key(&format).into()
    }

    unsafe fn open_clipboard(&self, hwnd: HWND) -> BOOL {
        self.say(format!("OpenClipboard {}", self.window_name(hwnd)));
        (ask("Open", &[]) == 0).into()
    }

    unsafe fn close_clipboard(&self) -> BOOL {
        self.say("CloseClipboard".to_owned());
        1
    }

    unsafe fn empty_clipboard(&self) -> BOOL {
        self.say("EmptyClipboard".to_owned());
        self.forget_clipboard();
        1
    }

    unsafe fn get_clipboard_data(&self, format: u32) -> HANDLE {
        self.say(format!("GetClipboardData {}", self.format_name(format)));
        self.clipboard.borrow().get(&format).map_or(ptr::null_mut(), |&memory| ptr::with_exposed_provenance_mut(memory))
    }

    unsafe fn set_clipboard_data(&self, format: u32, data: HANDLE) -> HANDLE {
        self.line(&format!("SetClipboardData {}", self.format_name(format)), &[], &memory_bytes(data));
        if ask("Set", &[]) != 0 {
            return ptr::null_mut();
        }
        Self::free(self.clipboard.borrow_mut().insert(format, data.expose_provenance()));
        data
    }

    unsafe fn sleep(&self, milliseconds: u32) {
        self.say(format!("Sleep {milliseconds}"));
    }

    unsafe fn set_timer(&self, _hwnd: HWND, id: usize, elapse: u32, _function: TIMERPROC) -> usize {
        self.say(format!("SetTimer {id} {elapse}"));
        if ask("Timer", &[]) != 0 {
            return 0;
        }
        self.timers.borrow_mut().insert(id, elapse);
        id
    }

    unsafe fn set_coalescable_timer(&self, _hwnd: HWND, id: usize, elapse: u32, _function: TIMERPROC, tolerance: u32) -> usize {
        self.say(format!("SetCoalescableTimer {id} {elapse} {tolerance}"));
        self.timers.borrow_mut().insert(id, elapse);
        id
    }

    unsafe fn kill_timer(&self, _hwnd: HWND, id: usize) -> BOOL {
        self.say(format!("KillTimer {id}"));
        self.timers.borrow_mut().remove(&id).is_some().into()
    }

    unsafe fn get_tick_count(&self) -> u32 {
        self.ticks.get()
    }

    unsafe fn get_message_time(&self) -> i32 {
        self.message_time.get()
    }

    unsafe fn msg_wait_for_multiple_objects(&self, count: u32, _handles: *const HANDLE, _wait_all: BOOL, milliseconds: u32, wake_mask: u32) -> u32 {
        self.say(format!("MsgWait {count} {milliseconds} {wake_mask:#x}"));
        if self.input_waits.get() { WAIT_OBJECT_0 } else { WAIT_TIMEOUT }
    }

    unsafe fn track_mouse_event(&self, event: *mut TRACKMOUSEEVENT) -> BOOL {
        let event = unsafe { &*event };
        self.say(format!("TrackMouseEvent {} {}", event.dwFlags, self.window_name(event.hwndTrack)));
        1
    }

    unsafe fn set_cursor(&self, cursor: HCURSOR) -> HCURSOR {
        self.say(format!("SetCursor {}", Self::cursor_name(cursor)));
        ptr::null_mut()
    }

    unsafe fn track_popup_menu(&self, menu: HMENU, flags: u32, x: i32, y: i32, _reserved: i32, hwnd: HWND, _rc: *const RECT) -> BOOL {
        let mut items = String::new();
        for i in 0..unsafe { GetMenuItemCount(menu) } {
            let mut text = [0u8; 64];
            unsafe {
                GetMenuStringA(menu, i as u32, text.as_mut_ptr(), text.len() as i32, MF_BYPOSITION);
                let text = CStr::from_bytes_until_nul(&text).unwrap().to_string_lossy();
                write!(items, " [{} {} {text}]", GetMenuItemID(menu, i), GetMenuState(menu, i as u32, MF_BYPOSITION)).unwrap();
            }
        }
        self.say(format!("TrackPopupMenu {flags} {x} {y} {}{items}", self.window_name(hwnd)));
        1
    }

    unsafe fn system_parameters_info(&self, action: u32, parameter: u32, value: *mut c_void, win_ini: u32) -> BOOL {
        let answer = match action {
            SPI_GETWHEELSCROLLLINES => self.wheel_lines.get(),
            SPI_GETWHEELSCROLLCHARS => {
                if self.wheel_chars.get() == 99 {
                    return 0;
                }
                self.wheel_chars.get()
            }
            SPI_GETMOUSEVANISH => self.mouse_vanishes.get().into(),
            SPI_GETFONTSMOOTHINGCONTRAST => self.contrast.get(),
            _ => panic!("SystemParametersInfo {action} {parameter} {win_ini}"),
        };
        unsafe { value.cast::<u32>().write(answer) };
        1
    }

    unsafe fn get_caret_blink_time(&self) -> u32 {
        self.blink_time.get()
    }

    unsafe fn notify_win_event(&self, event: u32, hwnd: HWND, object: i32, child: i32) {
        self.say(format!("NotifyWinEvent {event:#x} {} {object} {child}", self.window_name(hwnd)));
    }

    unsafe fn def_window_proc(&self, hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
        // Whatever could start a menu or a loop of its own, reach the input method, or go
        // to the parent of the parent ends here.
        let ends_here = matches!(
            message,
            WM_IME_SETCONTEXT..=WM_IME_KEYUP
                | WM_IME_STARTCOMPOSITION..=WM_IME_KEYLAST
                | WM_INPUTLANGCHANGE
                | WM_INPUTLANGCHANGEREQUEST
                | WM_KEYFIRST..=WM_KEYLAST
                | WM_SYSCOMMAND
                | WM_NCLBUTTONDOWN
                | WM_NCLBUTTONDBLCLK
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
                | WM_MOUSEACTIVATE
                | WM_CONTEXTMENU
        );
        let name = self.window_name(hwnd);
        if ends_here {
            self.say(format!("DefWindowProc {name} {message:#x} {w_param:#x} {l_param:#x}"));
            return (message % 7) as LRESULT;
        }
        self.say(format!("DefWindowProc {name} {message:#x}"));
        unsafe { DefWindowProcW(hwnd, message, w_param, l_param) }
    }

    unsafe fn ole_initialize(&self, _reserved: *const c_void) -> i32 {
        if ask("OleInitialize", &[]) == 0 { S_OK } else { E_FAIL }
    }

    unsafe fn ole_uninitialize(&self) {
        log("OleUninitialize", &[], &[]);
    }

    unsafe fn register_drag_drop(&self, _hwnd: HWND, target: *mut c_void) -> i32 {
        log("RegisterDragDrop", &[], &[]);
        self.drop_target.replace(unsafe { IDropTarget::from_raw_borrowed(&target) }.cloned());
        S_OK
    }

    unsafe fn revoke_drag_drop(&self, _hwnd: HWND) -> i32 {
        log("RevokeDragDrop", &[], &[]);
        self.drop_target.take();
        S_OK
    }

    unsafe fn do_drag_drop(&self, data: *mut c_void, source: *mut c_void, allowed_effects: u32, effect: *mut u32) -> i32 {
        self.line("DoDragDrop", &[allowed_effects.into()], &[]);
        // SAFETY: the interfaces of the window, which says so.
        let dragged = unsafe { IDataObject::from_raw_borrowed(&data).cloned().zip(IDropSource::from_raw_borrowed(&source).cloned()) };
        assert!(dragged.is_some(), "the interfaces of the window");
        self.dragged.replace(dragged);
        for step in self.drag_steps.take() {
            run_drag_step(self, step);
        }
        if let Some(watch) = self.drag_watch.take() {
            watch();
        }
        self.dragged.take();
        let (result, chosen) = self.drag_result.get();
        unsafe { effect.write(chosen) };
        result
    }

    unsafe fn clsid_from_prog_id(&self, name: PCWSTR, class: *mut windows_sys::core::GUID) -> i32 {
        let name = unsafe { windows_core::PCWSTR(name).to_string() }.unwrap();
        unsafe { class.write(windows_sys::core::GUID::from_u128(0x15)) };
        ask(&format!("CLSIDFromProgID {name}"), &[]) as i32
    }

    unsafe fn co_create_instance(
        &self,
        class: *const windows_sys::core::GUID,
        outer: *mut c_void,
        context: u32,
        interface: *const windows_sys::core::GUID,
        object: *mut *mut c_void,
    ) -> i32 {
        assert!(outer.is_null() && unsafe { (*class).data1 == 0 && (*class).data4[7] == 0x15 }, "the class that was found");
        match ask("CoCreateInstance", &[context.into()]) as i32 {
            error @ ..=-1 => error,
            // A success without an object
            1 => S_OK,
            _ => unsafe { TestDictionary::create().query(interface.cast(), object) }.0,
        }
    }
}

/// The fields of a structure for reconversion and its text.
pub fn reconvert_fields(rc: &RECONVERTSTRING) -> String {
    let text = unsafe { std::slice::from_raw_parts((&raw const *rc).add(1).cast::<u16>(), rc.dwStrLen as usize) };
    format!(
        "{} {} {} {} {} {} {} {text:x?}",
        rc.dwVersion, rc.dwStrLen, rc.dwStrOffset, rc.dwCompStrLen, rc.dwCompStrOffset, rc.dwTargetStrLen, rc.dwTargetStrOffset
    )
}

// Fonts and surfaces, the same as in native_sci_scintilla_win_oracle.cxx.

pub struct TestFont {
    size: f64,
    character_set: CharacterSet,
}

impl Font for TestFont {}

impl FontWin for TestFont {
    fn h_font(&self) -> HFONT {
        let lf = LOGFONTW { lfHeight: -(self.size as i32), ..Default::default() };
        unsafe { CreateFontIndirectW(&lf) }
    }
    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self { size: self.size, character_set: self.character_set })
    }
    fn get_character_set(&self) -> CharacterSet {
        self.character_set
    }
}

pub fn allocate_font(fp: &FontParameters<'_>) -> Box<dyn FontWin> {
    log("Font", &[fp.size, fp.weight.0.into(), f64::from(u8::from(fp.italic)), fp.character_set.0.into(), f64::from(fp.technology.0)], fp.face_name);
    if session().real_surfaces.get() {
        return surfaces::allocate_font(fp);
    }
    Box::new(TestFont { size: fp.size, character_set: fp.character_set })
}

/// Ascent, descent, internal leading, height and average width of a font.
pub fn font_metric(metric: i32, size: f64) -> f64 {
    match metric {
        0 => (size * 0.8125).round(),
        1 => (size * 0.25).round(),
        2 => (size * 0.0625).round(),
        3 => (size * 0.8125).round() + (size * 0.25).round(),
        _ => size * 0.53125,
    }
}

/// The width of text, and the position after the character of each byte.
pub fn measure(utf8: bool, size: f64, text: &[u8], mut positions: Option<&mut [f64]>) -> f64 {
    let mut x = 0.0;
    for (i, &byte) in text.iter().enumerate() {
        // A character of UTF-8 is as wide as its first byte says.
        if !utf8 || i == 0 || byte & 0xC0 != 0x80 {
            x += size * (0.375 + f64::from(byte & 7) * 0.0625);
        }
        if let Some(position) = positions.as_deref_mut().and_then(|positions| positions.get_mut(i)) {
            *position = x;
        }
    }
    x
}

fn size_of_font(font: Option<&dyn Font>) -> f64 {
    let font: Option<&dyn std::any::Any> = font_win(font).map(|font| font as _);
    font.and_then(|font| font.downcast_ref::<TestFont>()).map_or(0.0, |font| font.size)
}

fn colour(colour: ColourRGBA) -> f64 {
    f64::from(colour.as_integer() as u32)
}

fn flag(value: bool) -> f64 {
    value.into()
}

/// The layout of a line of so many bytes. Every one is as wide, from left to right,
/// whatever the direction of the text.
struct TestLayout(usize);

impl IScreenLineLayout for TestLayout {
    fn position_from_x(&mut self, x_distance: XYPosition, _char_position: bool) -> usize {
        ((x_distance.max(0.0) / 8.0) as usize).min(self.0)
    }
    fn x_from_position(&mut self, caret_position: usize) -> XYPosition {
        caret_position as f64 * 8.0
    }
    fn find_range_intervals(&mut self, start: usize, end: usize) -> Vec<Interval> {
        vec![Interval { left: self.x_from_position(start), right: self.x_from_position(end) }]
    }
}

pub struct TestSurface {
    technology: Technology,
    unicode: bool,
}

impl TestSurface {
    fn shape(name: &str, rc: PRectangle, more: &[f64]) {
        let values: Vec<f64> = [rc.left, rc.top, rc.right, rc.bottom].iter().chain(more).copied().collect();
        log(name, &values, &[]);
    }

    fn points(name: &str, pts: &[Point], more: [f64; 2]) {
        let values: Vec<f64> = more.into_iter().chain(pts.iter().flat_map(|pt| [pt.x, pt.y])).collect();
        log(name, &values, &[]);
    }

    fn text(name: &str, rc: PRectangle, font: Option<&dyn Font>, ybase: f64, text: &[u8], fore: ColourRGBA, back: Option<ColourRGBA>) {
        log(name, &[rc.left, rc.top, rc.right, rc.bottom, size_of_font(font), ybase, colour(fore), back.map_or(-1.0, colour)], text);
    }
}

impl Surface for TestSurface {
    fn init(&mut self, wid: WindowId) {
        log("Init", &[flag(!wid.is_null())], &[]);
    }
    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId) {
        log("InitDrawing", &[flag(!sid.is_null()), flag(!wid.is_null())], &[]);
    }
    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface> {
        log("AllocatePixMap", &[width.into(), height.into()], &[]);
        Box::new(Self { technology: self.technology, unicode: false })
    }
    fn set_mode(&mut self, mode: SurfaceMode) {
        self.unicode = mode.code_page == 65001;
        log("SetMode", &[mode.code_page.into(), flag(mode.bidi_r2l)], &[]);
    }
    fn release(&mut self) {
        log("Release", &[], &[]);
    }
    fn supports_feature(&mut self, feature: Supports) -> i32 {
        (feature != Supports::ThreadSafeMeasureWidths).into()
    }
    fn initialised(&mut self) -> bool {
        true
    }
    fn log_pixels_y(&mut self) -> i32 {
        96
    }
    fn pixel_divisions(&mut self) -> i32 {
        1
    }
    fn device_height_font(&mut self, points: i32) -> i32 {
        points
    }
    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke) {
        log("LineDraw", &[start.x, start.y, end.x, end.y, colour(stroke.colour), stroke.width], &[]);
    }
    fn poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        Self::points("PolyLine", pts, [colour(stroke.colour), stroke.width]);
    }
    fn polygon(&mut self, pts: &[Point], fs: FillStroke) {
        Self::points("Polygon", pts, [colour(fs.fill.colour), colour(fs.stroke.colour)]);
    }
    fn rectangle_draw(&mut self, rc: PRectangle, fs: FillStroke) {
        Self::shape("RectangleDraw", rc, &[colour(fs.fill.colour), colour(fs.stroke.colour)]);
    }
    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        Self::shape("RectangleFrame", rc, &[colour(stroke.colour), stroke.width]);
    }
    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        Self::shape("FillRectangle", rc, &[colour(fill.colour)]);
    }
    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill) {
        Self::shape("FillRectangleAligned", rc, &[colour(fill.colour)]);
    }
    fn fill_rectangle_pattern(&mut self, rc: PRectangle, _surface_pattern: &mut dyn Surface) {
        Self::shape("FillPattern", rc, &[]);
    }
    fn rounded_rectangle(&mut self, rc: PRectangle, fs: FillStroke) {
        Self::shape("RoundedRectangle", rc, &[colour(fs.fill.colour), colour(fs.stroke.colour)]);
    }
    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fs: FillStroke) {
        Self::shape("AlphaRectangle", rc, &[corner_size, colour(fs.fill.colour), colour(fs.stroke.colour)]);
    }
    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        Self::shape("GradientRectangle", rc, &[stops.len() as f64, f64::from(options as i32)]);
    }
    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, _pixels_image: &[u8]) {
        Self::shape("DrawRGBAImage", rc, &[width.into(), height.into()]);
    }
    fn ellipse(&mut self, rc: PRectangle, fs: FillStroke) {
        Self::shape("Ellipse", rc, &[colour(fs.fill.colour), colour(fs.stroke.colour)]);
    }
    fn stadium(&mut self, rc: PRectangle, fs: FillStroke, ends: Ends) {
        Self::shape("Stadium", rc, &[colour(fs.fill.colour), colour(fs.stroke.colour), ends.0.into()]);
    }
    fn copy(&mut self, rc: PRectangle, from: Point, _surface_source: &mut dyn Surface) {
        Self::shape("Copy", rc, &[from.x, from.y]);
    }
    fn layout(&mut self, screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        log("Layout", &[screen_line.width(), screen_line.representation_count() as f64], screen_line.text());
        Some(Box::new(TestLayout(screen_line.length())))
    }
    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::text("DrawTextNoClip", rc, font, ybase, text, fore, Some(back));
    }
    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::text("DrawTextClipped", rc, font, ybase, text, fore, Some(back));
    }
    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        Self::text("DrawTextTransparent", rc, font, ybase, text, fore, None);
    }
    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        measure(self.unicode, size_of_font(font), text, Some(positions));
    }
    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        measure(self.unicode, size_of_font(font), text, None)
    }
    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::text("DrawTextNoClipUTF8", rc, font, ybase, text, fore, Some(back));
    }
    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::text("DrawTextClippedUTF8", rc, font, ybase, text, fore, Some(back));
    }
    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        Self::text("DrawTextTransparentUTF8", rc, font, ybase, text, fore, None);
    }
    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        measure(true, size_of_font(font), text, Some(positions));
    }
    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        measure(true, size_of_font(font), text, None)
    }
    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font_metric(0, size_of_font(font))
    }
    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font_metric(1, size_of_font(font))
    }
    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font_metric(2, size_of_font(font))
    }
    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font_metric(3, size_of_font(font))
    }
    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font_metric(4, size_of_font(font))
    }
    fn set_clip(&mut self, rc: PRectangle) {
        Self::shape("SetClip", rc, &[]);
    }
    fn pop_clip(&mut self) {
        log("PopClip", &[], &[]);
    }
    fn flush_cached_state(&mut self) {
        log("FlushCachedState", &[], &[]);
    }
    fn flush_drawing(&mut self) {
        log("FlushDrawing", &[], &[]);
    }
}

pub struct TestSurfaces;

impl SurfaceFactory for TestSurfaces {
    fn allocate(&self, technology: Technology) -> Box<dyn Surface> {
        log("Allocate", &[f64::from(technology.0)], &[]);
        if session().real_surfaces.get() {
            return Win32Surfaces.allocate(technology);
        }
        Box::new(TestSurface { technology, unicode: false })
    }
    fn create_dc_target(&self, dpi: f32) -> Option<Box<dyn DcTarget>> {
        struct ListTarget(Rc<TestTarget>);
        impl DcTarget for ListTarget {
            fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool {
                bind_dc(hdc, rc)
            }
            fn surface_id(&self) -> SurfaceId {
                RenderTarget::surface_id(&*self.0)
            }
            fn begin_draw(&self) {
                RenderTarget::begin_draw(&*self.0);
            }
            fn end_draw(&self) -> bool {
                ask("EndDraw", &[]) == 0
            }
        }
        if session().real_surfaces.get() {
            return Win32Surfaces.create_dc_target(dpi);
        }
        if ask("LoadD2D", &[]) != 0 || ask("CreateDCRenderTarget", &[BGRA, 1.0, dpi.into()]) != 0 {
            return None;
        }
        Some(Box::new(ListTarget(TestTarget::new(TargetKind::DeviceContextOfGdi))))
    }
    fn paint_arrow(&self, helper: &CursorHelper, fill_colour: COLORREF, stroke_colour: COLORREF) -> bool {
        session().real_surfaces.get() && Win32Surfaces.paint_arrow(helper, fill_colour, stroke_colour)
    }
}

// Direct2D, doing in the same order what the original does behind the seam.

/// `DXGI_FORMAT_B8G8R8A8_UNORM`.
const BGRA: f64 = 87.0;
/// `D2D1_ALPHA_MODE_IGNORE`.
const IGNORE_ALPHA: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum TargetKind {
    DeviceContextOfGdi,
    SwapChain,
    Window,
}

struct TestTarget {
    kind: TargetKind,
    session: Rc<Session>,
}

impl TestTarget {
    fn new(kind: TargetKind) -> Rc<Self> {
        let session = session();
        session.live_targets.set(session.live_targets.get() + 1);
        Rc::new(Self { kind, session })
    }
}

impl Drop for TestTarget {
    fn drop(&mut self) {
        self.session.live_targets.set(self.session.live_targets.get() - 1);
    }
}

impl RenderTarget for TestTarget {
    fn surface_id(&self) -> SurfaceId {
        (&raw const *self).cast_mut().cast()
    }
    fn begin_draw(&self) {
        log("BeginDraw", &[], &[]);
    }
    fn end_draw(&self) -> DrawResult {
        if ask("EndDraw", &[]) == 2 { DrawResult::RecreateTarget } else { DrawResult::Finished }
    }
}

fn bind_dc(hdc: HDC, rc: &RECT) -> bool {
    ask("BindDC", &[flag(!hdc.is_null()), rc.left.into(), rc.top.into(), rc.right.into(), rc.bottom.into()]) == 0
}

#[derive(Default)]
struct TestTargets {
    target: RefCell<Option<Rc<TestTarget>>>,
    device: Cell<bool>,
    swap_chain: Cell<bool>,
    /// Whether there are parameters, and the gamma of the user's.
    params: Cell<Option<Option<f32>>>,
}

impl TestTargets {
    fn kind(&self) -> Option<TargetKind> {
        self.target.borrow().as_ref().map(|target| target.kind)
    }

    /// `Create3D`.
    fn create_device(&self) -> bool {
        if !self.device.get() {
            self.release();
            self.swap_chain.set(false);
            self.device.set(ask("CreateD3D", &[]) == 0 && ask("CreateDevice", &[]) == 0);
        }
        self.device.get()
    }

    /// `SetBackBuffer`.
    fn set_back_buffer(&self, hwnd: HWND) -> bool {
        let dpi = f64::from(crate::sci::win32::dpi::dpi_for_window(hwnd));
        let made = ask("GetBuffer", &[]) == 0 && ask("CreateBitmapFromDxgiSurface", &[dpi, dpi]) == 0;
        if made {
            log("SetTarget", &[1.0], &[]);
        }
        made
    }

    /// `CreateSwapChain`.
    fn create_swap_chain(&self, hwnd: HWND) -> bool {
        self.swap_chain.set(false);
        let made = ask("GetAdapter", &[]) == 0
            && ask("GetParent", &[]) == 0
            && ask("CreateSwapChainForHwnd", &[BGRA, 2.0]) == 0
            && self.set_back_buffer(hwnd);
        self.swap_chain.set(made);
        made
    }
}

fn create_window_target(properties: &WindowTargetProperties) -> Option<Rc<TestTarget>> {
    let values = [properties.width.into(), properties.height.into(), properties.dpi.into(), flag(properties.retain_contents)];
    (ask("CreateHwndRenderTarget", &values) == 0).then(|| TestTarget::new(TargetKind::Window))
}

impl RenderTargets for TestTargets {
    fn load(&self) -> bool {
        ask("LoadD2D", &[]) == 0
    }

    fn update_rendering_params(&self, monitor: HMONITOR, gamma: &dyn Fn() -> Option<f32>) -> bool {
        if ask("CreateMonitorRenderingParams", &[flag(!monitor.is_null())]) != 0 {
            return false;
        }
        self.params.set(Some(gamma().filter(|&gamma| ask("CreateCustomRenderingParams", &[gamma.into()]) == 0)));
        true
    }

    fn has_rendering_params(&self) -> bool {
        self.params.get().is_some()
    }

    fn set_rendering_params(&self, _surface: &mut dyn Surface) {
        let params = self.params.get();
        log("SetRenderingParams", &[flag(params.is_some()), params.flatten().unwrap_or_default().into()], &[]);
    }

    fn create(&self, request: TargetRequest) {
        match request {
            TargetRequest::DeviceContextOfGdi => {
                if ask("CreateDCRenderTarget", &[BGRA, IGNORE_ALPHA, 96.0]) == 0 {
                    self.target.replace(Some(TestTarget::new(TargetKind::DeviceContextOfGdi)));
                }
            }
            TargetRequest::SwapChain { hwnd } => {
                if self.create_device() && ask("CreateDeviceContext", &[]) == 0 {
                    self.target.replace(Some(TestTarget::new(TargetKind::SwapChain)));
                    if !self.create_swap_chain(hwnd) {
                        self.release();
                    }
                }
            }
            TargetRequest::Window(properties) => {
                self.target.replace(create_window_target(&properties));
            }
        }
    }

    fn target(&self) -> Option<Rc<dyn RenderTarget>> {
        self.target.borrow().clone().map(|target| target as Rc<dyn RenderTarget>)
    }

    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool {
        self.kind() != Some(TargetKind::DeviceContextOfGdi) || bind_dc(hdc, rc)
    }

    fn release(&self) {
        self.target.take();
    }

    fn has_window_target(&self) -> bool {
        self.kind() == Some(TargetKind::Window)
    }

    fn resize_window_target(&self, width: u32, height: u32) -> bool {
        ask("Resize", &[width.into(), height.into()]) == 0
    }

    fn has_swap_chain(&self) -> bool {
        self.swap_chain.get()
    }

    fn has_swap_chain_target(&self) -> bool {
        self.kind() == Some(TargetKind::SwapChain)
    }

    fn present(&self) -> bool {
        ask("Present1", &[1.0]) == 0
    }

    fn resize_swap_chain(&self, hwnd: HWND) -> bool {
        log("SetTarget", &[0.0], &[]);
        ask("ResizeBuffers", &[]) == 0 && self.set_back_buffer(hwnd)
    }

    fn create_popup_target(&self, properties: &WindowTargetProperties) -> Option<Rc<dyn RenderTarget>> {
        create_window_target(properties).map(|target| target as Rc<dyn RenderTarget>)
    }
}

/// A dictionary that knows two characters. What each method answers instead can be given in
/// `Session::answers`: an error, or how it succeeds.
#[implement(IHanjaDic)]
struct TestDictionary {
    session: Rc<Session>,
}

impl TestDictionary {
    fn create() -> IHanjaDic {
        let session = session();
        session.live_dictionaries.set(session.live_dictionaries.get() + 1);
        Self { session }.into()
    }

    const fn reading(character: u16) -> Option<u16> {
        match character {
            0x6F22 => Some(0xD55C),
            0x5B57 => Some(0xC790),
            _ => None,
        }
    }
}

impl Drop for TestDictionary {
    fn drop(&mut self) {
        self.session.live_dictionaries.set(self.session.live_dictionaries.get() - 1);
    }
}

impl IHanjaDic_Impl for TestDictionary_Impl {
    unsafe fn OpenMainDic(&self) -> HRESULT {
        HRESULT(ask("OpenMainDic", &[]) as i32)
    }

    unsafe fn CloseMainDic(&self) -> HRESULT {
        HRESULT(ask("CloseMainDic", &[]) as i32)
    }

    unsafe fn GetHanjaWords(&self, _hangul: *const u16, _hanja: *mut c_void, _found: *mut i16) -> HRESULT {
        panic!("a method that is not known to be used");
    }

    unsafe fn GetHanjaChars(&self, _hangul: u16, _hanja: *mut BSTR, _found: *mut i16) -> HRESULT {
        panic!("a method that is not known to be used");
    }

    /// 1 succeeds in another way, 2 with empty text and 3 with none.
    unsafe fn HanjaToHangul(&self, hanja: *const u16, hangul: *mut BSTR) -> HRESULT {
        // SAFETY: the caller's, which keeps it.
        let hanja = ManuallyDrop::new(unsafe { BSTR::from_raw(hanja) });
        let values: Vec<f64> = hanja.iter().map(|&unit| unit.into()).collect();
        let answer = ask("HanjaToHangul", &values) as i32;
        // A real one is longer than what is taken from it, and there is one after an error too.
        let reading = TestDictionary::reading(hanja[0]).unwrap_or(u16::from(b'?'));
        let text = match answer {
            2 => unsafe { SysAllocStringLen(ptr::null(), 0) },
            3 => ptr::null(),
            _ => BSTR::from_wide(&[reading, 0xAC00]).into_raw(),
        };
        unsafe { hangul.write(BSTR::from_raw(text)) };
        HRESULT(if answer > 1 { S_OK } else { answer })
    }

    /// Above 0 a kind for any character.
    unsafe fn GetHanjaType(&self, hanja: u16, kind: *mut i32) -> HRESULT {
        let answer = ask("GetHanjaType", &[hanja.into()]) as i32;
        unsafe { kind.write(if answer > 0 { answer } else { TestDictionary::reading(hanja).is_some().into() }) };
        HRESULT(answer.min(0))
    }
}

/// Text from another program: what the session has in `dropped_text`.
#[implement(IDataObject)]
struct OtherProgram;

impl IDataObject_Impl for OtherProgram_Impl {
    fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
        let format = unsafe { &*format };
        let session = session();
        session.say(format!("QueryGetData {} {} {} {}", session.format_name(format.cfFormat.into()), format.dwAspect, format.lindex, format.tymed));
        let has_text = format.cfFormat == CF_UNICODETEXT && session.dropped_text.borrow().is_some();
        let is_rectangular = u32::from(format.cfFormat) == session.format("MSDEVColumnSelect") && session.dropped_rectangular.get();
        HRESULT(if has_text || is_rectangular { S_OK } else { S_FALSE })
    }

    fn GetData(&self, format: *const FORMATETC) -> windows_core::Result<STGMEDIUM> {
        let format = unsafe { &*format };
        let session = session();
        session.say(format!("GetData {} {} {} {}", session.format_name(format.cfFormat.into()), format.dwAspect, format.lindex, format.tymed));
        let memory = match ask("Dropped", &[]) {
            0 => {
                let text = session.dropped_text.borrow().clone().ok_or(HRESULT(DV_E_FORMATETC))?;
                global_memory(&wide_bytes(&text))
            }
            // A success without any memory
            1 => ptr::null_mut(),
            _ => return Err(HRESULT(E_FAIL).into()),
        };
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL as u32, u: STGMEDIUM_0 { hGlobal: HGLOBAL(memory) }, pUnkForRelease: ManuallyDrop::new(None) })
    }

    fn GetDataHere(&self, _format: *const FORMATETC, _medium: *mut STGMEDIUM) -> windows_core::Result<()> {
        Err(HRESULT(E_NOTIMPL).into())
    }
    fn GetCanonicalFormatEtc(&self, _format: *const FORMATETC, _canonical: *mut FORMATETC) -> HRESULT {
        HRESULT(E_NOTIMPL)
    }
    fn SetData(&self, _format: *const FORMATETC, _medium: *const STGMEDIUM, _release: windows_core::BOOL) -> windows_core::Result<()> {
        Err(HRESULT(E_NOTIMPL).into())
    }
    fn EnumFormatEtc(&self, _direction: u32) -> windows_core::Result<IEnumFORMATETC> {
        Err(HRESULT(E_NOTIMPL).into())
    }
    fn DAdvise(&self, _format: *const FORMATETC, _flags: u32, _sink: Ref<IAdviseSink>) -> windows_core::Result<u32> {
        Err(HRESULT(E_NOTIMPL).into())
    }
    fn DUnadvise(&self, _connection: u32) -> windows_core::Result<()> {
        Err(HRESULT(E_NOTIMPL).into())
    }
    fn EnumDAdvise(&self) -> windows_core::Result<IEnumSTATDATA> {
        Err(HRESULT(E_NOTIMPL).into())
    }
}

/// All of the above for `register_classes`.
pub struct TestServices;

impl TestServices {
    pub fn shared() -> Arc<dyn PlatformServices> {
        Arc::new(Self)
    }
}

impl PlatformServices for TestServices {
    fn surfaces(&self) -> Rc<dyn SurfaceFactory> {
        Rc::new(TestSurfaces)
    }
    fn render_targets(&self) -> Box<dyn RenderTargets> {
        if session().real_surfaces.get() { Box::new(WindowTargets::default()) } else { Box::new(TestTargets::default()) }
    }
    fn hanja_dictionary(&self) -> Rc<dyn HanjaDictionary> {
        Rc::new(ImeHanjaDictionary)
    }
    fn drag_and_drop(&self) -> Rc<dyn DragAndDrop> {
        Rc::new(OleDragAndDrop)
    }
}
