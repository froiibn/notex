//! The window classes with their procedures, the functions that are called instead of
//! sending messages, and what ScintillaDLL.cxx does when the library is loaded.

use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowLongPtrW, LoadCursorW, RegisterClassExW, UnregisterClassW, CREATESTRUCTW, CS_GLOBALCLASS, CS_HREDRAW, CS_VREDRAW,
    GWLP_HINSTANCE, HTCAPTION, IDC_ARROW, WM_CREATE, WM_LBUTTONDOWN, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_PAINT,
    WM_SETCURSOR, WNDCLASSEXW, WS_POPUP,
};

use super::mouse::{point_from_l_param, win_point_from_l_param};
use super::seam::PlatformServices;
use super::{system, ScintillaWin};
use crate::sci::editor::Message;
use crate::sci::win32::{platform_finalise, platform_initialise, point_from_win_point, pointer_from_window, set_window_pointer};

/// The class of the editor. With the C++ engine, which registers "Scintilla" in the same
/// process, it needs another name.
pub const SCINTILLA_CLASS_NAME: PCWSTR = if cfg!(feature = "cpp-engine") { w!("NoteXScintilla") } else { w!("Scintilla") };
/// The class of the call tip, in the same way.
pub const CALL_TIP_CLASS_NAME: PCWSTR = if cfg!(feature = "cpp-engine") { w!("NoteXCallTip") } else { w!("CallTip") };

/// The classes of the process (the static members of the original).
struct Registration {
    /// The module of the classes, a handle.
    instance: usize,
    scintilla_atom: u16,
    call_tip_atom: u16,
    /// `Prepare` was called.
    prepared: bool,
    services: Option<Arc<dyn PlatformServices>>,
}

static REGISTRATION: Mutex<Registration> =
    Mutex::new(Registration { instance: 0, scintilla_atom: 0, call_tip_atom: 0, prepared: false, services: None });

/// Not held while a window is created or a message is sent.
fn registration() -> MutexGuard<'static, Registration> {
    REGISTRATION.lock().unwrap_or_else(PoisonError::into_inner)
}

fn class_atom(atom: u16) -> PCWSTR {
    ptr::without_provenance(atom.into())
}

impl Registration {
    fn instance(&self) -> *mut c_void {
        ptr::with_exposed_provenance_mut(self.instance)
    }

    /// `Prepare`: once, before the first window. Only now as it is for the DPI of the
    /// application, which it may set after loading the library.
    fn prepare(&mut self) {
        if self.prepared {
            return;
        }
        self.prepared = true;
        platform_initialise(self.instance());
        self.call_tip_atom = register_class(self.instance(), CALL_TIP_CLASS_NAME, call_tip_wnd_proc, unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) });
    }
}

type WindowProcedure = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

fn register_class(instance: *mut c_void, name: PCWSTR, procedure: WindowProcedure, cursor: *mut c_void) -> u16 {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_GLOBALCLASS | CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(procedure),
        cbWndExtra: size_of::<*const ScintillaWin>() as i32,
        hInstance: instance,
        hCursor: cursor,
        lpszClassName: name,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&class) }
}

/// `Scintilla_RegisterClasses` and `ScintillaWin::Register`: register the class of the
/// editor as a wide character window. `services` are for all windows created from now on.
/// Must be called once only, or after `release_resources`.
pub fn register_classes(instance: *mut c_void, services: Arc<dyn PlatformServices>) -> bool {
    let mut registration = registration();
    registration.instance = instance.expose_provenance();
    registration.services = Some(services);
    registration.scintilla_atom = register_class(instance, SCINTILLA_CLASS_NAME, scintilla_wnd_proc, ptr::null_mut());
    registration.scintilla_atom != 0
}

/// `ResourcesRelease`, and with false `Scintilla_ReleaseResources`. There must be no
/// windows any more. Releasing Direct2D is up to the surfaces.
pub fn release_resources(from_dll_main: bool) -> bool {
    let mut registration = registration();
    let mut result = true;
    for atom in [std::mem::take(&mut registration.scintilla_atom), std::mem::take(&mut registration.call_tip_atom)] {
        if atom != 0 && unsafe { UnregisterClassW(class_atom(atom), registration.instance()) } == 0 {
            result = false;
        }
    }
    registration.prepared = false;
    registration.services = None;
    platform_finalise(from_dll_main);
    result
}

/// `DllMain` for `DLL_PROCESS_ATTACH`. False refuses to load the library.
pub fn library_attached(instance: *mut c_void, services: Arc<dyn PlatformServices>) -> bool {
    register_classes(instance, services)
}

/// `DllMain` for `DLL_PROCESS_DETACH`; nothing is released when the process ends.
pub fn library_detached(process_ends: bool) {
    if !process_ends {
        release_resources(true);
    }
}

/// The editor behind a window or direct pointer, kept alive while the result is.
///
/// # Safety
/// `pointer` is null or comes from `SCI_GETDIRECTPOINTER` or the slot of a window, and
/// its window exists.
unsafe fn editor_from_pointer(pointer: *const c_void) -> Option<Rc<ScintillaWin>> {
    let pointer = pointer.cast::<ScintillaWin>();
    if pointer.is_null() {
        return None;
    }
    // SAFETY: the window has a reference while it exists.
    unsafe {
        Rc::increment_strong_count(pointer);
        Some(Rc::from_raw(pointer))
    }
}

/// Gives up the reference of a window.
///
/// # Safety
/// `pointer` is from the slot of a window, which does not use it any more.
unsafe fn release_reference(pointer: *const c_void) {
    // SAFETY: the caller's promise.
    unsafe { Rc::decrement_strong_count(pointer.cast::<ScintillaWin>()) };
}

/// `SWndProc`: the window procedure of the editor.
unsafe extern "system" fn scintilla_wnd_proc(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let pointer = pointer_from_window(hwnd);
    // Find the object associated with window.
    let Some(sci) = (unsafe { editor_from_pointer(pointer) }) else {
        // There is none if WM_CREATE not seen yet
        if message == WM_CREATE {
            let services = {
                let mut registration = registration();
                registration.prepare();
                registration.services.clone()
            };
            if let Some(services) = services {
                // Create object associated with window
                let sci = ScintillaWin::new(hwnd, &services);
                set_window_pointer(hwnd, Rc::into_raw(Rc::clone(&sci)).cast());
                // SAFETY: the system's parameters.
                return unsafe { sci.wnd_proc(Message(message as i32), w_param, l_param) };
            }
        }
        return unsafe { system::def_window_proc(hwnd, message, w_param, l_param) };
    };
    if message == WM_NCDESTROY {
        sci.base.finalise();
        set_window_pointer(hwnd, ptr::null());
        drop(sci);
        // SAFETY: the slot had this reference.
        unsafe { release_reference(pointer) };
        return unsafe { system::def_window_proc(hwnd, message, w_param, l_param) };
    }
    // SAFETY: the system's parameters, or what an application sends.
    unsafe { sci.wnd_proc(Message(message as i32), w_param, l_param) }
}

/// `DirectFunction`: what `SCI_GETDIRECTFUNCTION` returns, and `Scintilla_DirectFunction`.
/// Only the thread of the window may call it.
///
/// # Safety
/// `pointer` is from `SCI_GETDIRECTPOINTER` of a window that still exists, and the
/// parameters are as the message asks for.
pub unsafe extern "system" fn direct_function(pointer: isize, message: u32, w_param: usize, l_param: isize) -> isize {
    // SAFETY: the caller's promise.
    unsafe { send_direct(ptr::with_exposed_provenance(pointer as usize), message, w_param, l_param, ptr::null_mut()) }
}

/// `DirectStatusFunction`: also gives the status of the editor.
///
/// # Safety
/// As for `direct_function`. `status` is null or can be written to.
pub unsafe extern "system" fn direct_status_function(pointer: isize, message: u32, w_param: usize, l_param: isize, status: *mut i32) -> isize {
    // SAFETY: the caller's promise.
    unsafe { send_direct(ptr::with_exposed_provenance(pointer as usize), message, w_param, l_param, status) }
}

/// `direct_status_function` for callers in Rust.
///
/// # Safety
/// As for `direct_status_function`.
pub unsafe fn send_direct(pointer: *const c_void, message: u32, w_param: usize, l_param: isize, status: *mut i32) -> isize {
    // SAFETY: the caller's promise.
    let Some(sci) = (unsafe { editor_from_pointer(pointer) }) else {
        return 0;
    };
    let result = unsafe { sci.wnd_proc(Message(message as i32), w_param, l_param) };
    if !status.is_null() {
        unsafe { status.write(sci.base.error_status.get().0) };
    }
    result
}

impl ScintillaWin {
    /// The override of `CreateCallTipWindow`.
    pub(super) fn create_call_tip(&self) {
        let call_tip = Rc::clone(&self.base.ct().w_call_tip);
        if call_tip.created() {
            return;
        }
        let window = unsafe {
            CreateWindowExW(
                0,
                CALL_TIP_CLASS_NAME,
                w!("ACallTip"),
                WS_POPUP,
                100,
                100,
                150,
                20,
                self.main_hwnd(),
                ptr::null_mut(),
                ptr::with_exposed_provenance_mut(GetWindowLongPtrW(self.main_hwnd(), GWLP_HINSTANCE) as usize),
                self.pointer(),
            )
        };
        call_tip.assign(window);
    }

    /// `CTProcessMessage`.
    fn call_tip_message(&self, hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
        match message {
            WM_PAINT => self.paint_call_tip(hwnd),
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                let mut pt = win_point_from_l_param(l_param);
                unsafe { ScreenToClient(hwnd, &mut pt) };
                self.base.ct_mut().mouse_click(point_from_win_point(pt));
                self.base.call_tip_click();
            }
            WM_LBUTTONDOWN => {
                // This does not fire due to the hit test code
                self.base.ct_mut().mouse_click(point_from_l_param(l_param));
                self.base.call_tip_click();
            }
            WM_SETCURSOR => {
                unsafe { system::set_cursor(LoadCursorW(ptr::null_mut(), IDC_ARROW)) };
            }
            WM_NCHITTEST => return HTCAPTION as LRESULT,
            _ => return unsafe { system::def_window_proc(hwnd, message, w_param, l_param) },
        }
        0
    }
}

/// `CTWndProc`: the window procedure of the call tip.
unsafe extern "system" fn call_tip_wnd_proc(hwnd: HWND, message: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let pointer = pointer_from_window(hwnd);
    // Find the object associated with window.
    let Some(sci) = (unsafe { editor_from_pointer(pointer) }) else {
        if message == WM_CREATE {
            // Associate CallTip object with window
            // SAFETY: the system's structure, with the pointer that `create_call_tip` gave.
            unsafe {
                let create: *const CREATESTRUCTW = ptr::with_exposed_provenance(l_param as usize);
                let pointer = (*create).lpCreateParams;
                if !pointer.is_null() {
                    Rc::increment_strong_count(pointer.cast::<ScintillaWin>().cast_const());
                }
                set_window_pointer(hwnd, pointer);
            }
            return 0;
        }
        return unsafe { system::def_window_proc(hwnd, message, w_param, l_param) };
    };
    if message == WM_NCDESTROY {
        set_window_pointer(hwnd, ptr::null());
        // SAFETY: the slot had this reference.
        unsafe { release_reference(pointer) };
        return unsafe { system::def_window_proc(hwnd, message, w_param, l_param) };
    }
    sci.call_tip_message(hwnd, message, w_param, l_param)
}
