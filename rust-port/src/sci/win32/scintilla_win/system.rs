//! The functions of Windows whose answers depend on the user's session, or which change it:
//! the keyboard, the input method, the clipboard, timers, the mouse, the user's settings,
//! and OLE with the COM classes it finds. This module, `ole` and `hanja` call them here, so
//! that tests can put a system of their own in place (`System`). Both sides of the differential test share one.

use std::ffi::c_void;

use windows_sys::core::{BOOL, GUID, HRESULT, PCWSTR, PSTR};
use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Globalization::GetLocaleInfoA;
use windows_sys::Win32::Graphics::Gdi::LOGFONTW;
use windows_sys::Win32::System::Com::{CLSIDFromProgID, CoCreateInstance};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Ole::{DoDragDrop, OleInitialize, OleUninitialize, RegisterDragDrop, RevokeDragDrop};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::Sleep;
use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
use windows_sys::Win32::UI::Input::Ime::{
    ImmEscapeW, ImmGetCompositionStringW, ImmGetContext, ImmNotifyIME, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionFontW,
    ImmSetCompositionStringW, ImmSetCompositionWindow, CANDIDATEFORM, COMPOSITIONFORM, HIMC,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, GetKeyboardLayout, TrackMouseEvent, HKL, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCaretBlinkTime, GetMessageTime, KillTimer, MsgWaitForMultipleObjects, SetCoalescableTimer, SetCursor, SetTimer,
    SystemParametersInfoW, TrackPopupMenu, HCURSOR, HMENU, TIMERPROC,
};

macro_rules! system_functions {
    ($($(#[$meta:meta])* fn $name:ident($($arg:ident: $type:ty),* $(,)?) $(-> $result:ty)? = $real:path;)*) => {
        $(
            $(#[$meta])*
            /// # Safety
            /// As for the function of Windows.
            pub unsafe fn $name($($arg: $type),*) $(-> $result)? {
                #[cfg(test)]
                if let Some(system) = system() {
                    // SAFETY: passed on.
                    return unsafe { system.$name($($arg),*) };
                }
                // SAFETY: passed on.
                unsafe { $real($($arg),*) }
            }
        )*

        /// A system for tests. What it does not answer itself goes to the real one.
        #[cfg(test)]
        pub trait System {
            $(
                /// # Safety
                /// As for the function of Windows.
                #[allow(clippy::too_many_arguments, reason = "TrackPopupMenu has seven")]
                unsafe fn $name(&self, $($arg: $type),*) $(-> $result)? {
                    // SAFETY: passed on.
                    unsafe { $real($($arg),*) }
                }
            )*
        }
    };
}

system_functions! {
    fn get_key_state(key: i32) -> i16 = GetKeyState;
    fn get_keyboard_layout(thread: u32) -> HKL = GetKeyboardLayout;
    fn get_locale_info_a(locale: u32, kind: u32, data: PSTR, length: i32) -> i32 = GetLocaleInfoA;

    fn imm_get_context(hwnd: HWND) -> HIMC = ImmGetContext;
    fn imm_release_context(hwnd: HWND, himc: HIMC) -> BOOL = ImmReleaseContext;
    fn imm_get_composition_string(himc: HIMC, index: u32, buffer: *mut c_void, length: u32) -> i32 = ImmGetCompositionStringW;
    fn imm_set_composition_string(himc: HIMC, index: u32, comp: *const c_void, comp_length: u32, read: *const c_void, read_length: u32) -> BOOL = ImmSetCompositionStringW;
    fn imm_set_composition_window(himc: HIMC, form: *const COMPOSITIONFORM) -> BOOL = ImmSetCompositionWindow;
    fn imm_set_candidate_window(himc: HIMC, form: *const CANDIDATEFORM) -> BOOL = ImmSetCandidateWindow;
    fn imm_set_composition_font(himc: HIMC, font: *const LOGFONTW) -> BOOL = ImmSetCompositionFontW;
    fn imm_notify_ime(himc: HIMC, action: u32, index: u32, value: u32) -> BOOL = ImmNotifyIME;
    fn imm_escape(hkl: HKL, himc: HIMC, escape: u32, data: *mut c_void) -> LRESULT = ImmEscapeW;

    fn register_clipboard_format(name: PCWSTR) -> u32 = RegisterClipboardFormatW;
    fn is_clipboard_format_available(format: u32) -> BOOL = IsClipboardFormatAvailable;
    fn open_clipboard(hwnd: HWND) -> BOOL = OpenClipboard;
    fn close_clipboard() -> BOOL = CloseClipboard;
    fn empty_clipboard() -> BOOL = EmptyClipboard;
    fn get_clipboard_data(format: u32) -> HANDLE = GetClipboardData;
    fn set_clipboard_data(format: u32, data: HANDLE) -> HANDLE = SetClipboardData;
    fn global_free(memory: HGLOBAL) -> HGLOBAL = GlobalFree;
    fn sleep(milliseconds: u32) = Sleep;

    fn set_timer(hwnd: HWND, id: usize, elapse: u32, function: TIMERPROC) -> usize = SetTimer;
    fn set_coalescable_timer(hwnd: HWND, id: usize, elapse: u32, function: TIMERPROC, tolerance: u32) -> usize = SetCoalescableTimer;
    fn kill_timer(hwnd: HWND, id: usize) -> BOOL = KillTimer;
    fn get_tick_count() -> u32 = GetTickCount;
    fn get_message_time() -> i32 = GetMessageTime;
    fn msg_wait_for_multiple_objects(count: u32, handles: *const HANDLE, wait_all: BOOL, milliseconds: u32, wake_mask: u32) -> u32 = MsgWaitForMultipleObjects;

    fn track_mouse_event(event: *mut TRACKMOUSEEVENT) -> BOOL = TrackMouseEvent;
    fn set_cursor(cursor: HCURSOR) -> HCURSOR = SetCursor;
    fn track_popup_menu(menu: HMENU, flags: u32, x: i32, y: i32, reserved: i32, hwnd: HWND, rc: *const RECT) -> BOOL = TrackPopupMenu;
    fn system_parameters_info(action: u32, parameter: u32, value: *mut c_void, win_ini: u32) -> BOOL = SystemParametersInfoW;
    fn get_caret_blink_time() -> u32 = GetCaretBlinkTime;
    fn notify_win_event(event: u32, hwnd: HWND, object: i32, child: i32) = NotifyWinEvent;

    fn ole_initialize(reserved: *const c_void) -> HRESULT = OleInitialize;
    fn ole_uninitialize() = OleUninitialize;
    fn register_drag_drop(hwnd: HWND, target: *mut c_void) -> HRESULT = RegisterDragDrop;
    fn revoke_drag_drop(hwnd: HWND) -> HRESULT = RevokeDragDrop;
    fn do_drag_drop(data: *mut c_void, source: *mut c_void, allowed_effects: u32, effect: *mut u32) -> HRESULT = DoDragDrop;
    fn clsid_from_prog_id(name: PCWSTR, class: *mut GUID) -> HRESULT = CLSIDFromProgID;
    fn co_create_instance(class: *const GUID, outer: *mut c_void, context: u32, interface: *const GUID, object: *mut *mut c_void) -> HRESULT = CoCreateInstance;

    /// For all messages that go to the system; the input method's change its state.
    fn def_window_proc(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT = DefWindowProcW;
}

#[cfg(test)]
thread_local! {
    static SYSTEM: std::cell::RefCell<Option<std::rc::Rc<dyn System>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn system() -> Option<std::rc::Rc<dyn System>> {
    // None also while the thread ends
    SYSTEM.try_with(|system| system.borrow().clone()).ok().flatten()
}

/// Use a system of one's own on this thread, or the real one again.
#[cfg(test)]
pub fn replace_system(system: Option<std::rc::Rc<dyn System>>) -> Option<std::rc::Rc<dyn System>> {
    SYSTEM.with(|current| current.replace(system))
}
