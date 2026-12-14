//! DPI helpers of PlatWin.cxx. The functions are looked up when the platform starts, as
//! in the original, and each helper falls back to older ones when one is missing.

use std::ffi::c_void;
use std::sync::{PoisonError, RwLock};

use windows_sys::core::{s, w, BOOL, HRESULT, PCSTR};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE, HWND, RECT, S_OK};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, GetDeviceCaps, MonitorFromWindow, HMONITOR, LOGPIXELSY, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::System::WindowsProgramming::MulDiv;
use windows_sys::Win32::UI::WindowsAndMessaging::{AdjustWindowRectEx, GetAncestor, GetSystemMetrics, GetWindowRect, GA_ROOT, SYSTEM_METRICS_INDEX, WS_EX_WINDOWEDGE};

use super::screen::monitor_from_rect;
use super::USER_DEFAULT_SCREEN_DPI;

type DpiAwarenessContext = *mut c_void;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: DpiAwarenessContext = std::ptr::without_provenance_mut(-4_isize as usize);
const DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED: DpiAwarenessContext = std::ptr::without_provenance_mut(-5_isize as usize);

type GetDpiForWindow = unsafe extern "system" fn(HWND) -> u32;
type GetDpiForSystem = unsafe extern "system" fn() -> u32;
type GetDpiForMonitor = unsafe extern "system" fn(HMONITOR, i32, *mut u32, *mut u32) -> HRESULT;
type GetSystemMetricsForDpi = unsafe extern "system" fn(i32, u32) -> i32;
type AdjustWindowRectExForDpi = unsafe extern "system" fn(*mut RECT, u32, BOOL, u32, u32) -> BOOL;
type AreDpiAwarenessContextsEqual = unsafe extern "system" fn(DpiAwarenessContext, DpiAwarenessContext) -> BOOL;
type GetWindowDpiAwarenessContext = unsafe extern "system" fn(HWND) -> DpiAwarenessContext;
type GetScaleFactorForMonitor = unsafe extern "system" fn(HMONITOR, *mut i32) -> HRESULT;
type SetThreadDpiAwarenessContext = unsafe extern "system" fn(DpiAwarenessContext) -> DpiAwarenessContext;

/// The functions of user32 and shcore that the system may not have.
#[derive(Clone, Copy)]
pub(super) struct DpiFunctions {
    /// System DPI, the same for all monitors.
    pub system_dpi: u32,
    pub get_dpi_for_window: Option<GetDpiForWindow>,
    pub get_dpi_for_monitor: Option<GetDpiForMonitor>,
    pub get_system_metrics_for_dpi: Option<GetSystemMetricsForDpi>,
    pub adjust_window_rect_ex_for_dpi: Option<AdjustWindowRectExForDpi>,
    pub are_dpi_awareness_contexts_equal: Option<AreDpiAwarenessContextsEqual>,
    pub get_window_dpi_awareness_context: Option<GetWindowDpiAwarenessContext>,
    pub get_scale_factor_for_monitor: Option<GetScaleFactorForMonitor>,
    pub set_thread_dpi_awareness_context: Option<SetThreadDpiAwarenessContext>,
    /// The address of shcore.dll while this module holds it.
    shcore: usize,
}

impl DpiFunctions {
    /// The state before the platform starts.
    pub const NONE: Self = Self {
        system_dpi: USER_DEFAULT_SCREEN_DPI,
        get_dpi_for_window: None,
        get_dpi_for_monitor: None,
        get_system_metrics_for_dpi: None,
        adjust_window_rect_ex_for_dpi: None,
        are_dpi_awareness_contexts_equal: None,
        get_window_dpi_awareness_context: None,
        get_scale_factor_for_monitor: None,
        set_thread_dpi_awareness_context: None,
        shcore: 0,
    };
}

static FUNCTIONS: RwLock<DpiFunctions> = RwLock::new(DpiFunctions::NONE);

pub(super) fn functions() -> DpiFunctions {
    *FUNCTIONS.read().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn set_functions(functions: DpiFunctions) {
    *FUNCTIONS.write().unwrap_or_else(PoisonError::into_inner) = functions;
}

/// `DLLFunction`: a function of a module, as a pointer of type `F`.
macro_rules! dll_function {
    ($module:expr, $name:expr, $kind:ty) => {{
        let module: HMODULE = $module;
        let name: PCSTR = $name;
        // The signature is the documented one of the named function.
        unsafe { GetProcAddress(module, name).map(|function| std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(function)) }
    }};
}

/// `LoadDpiForWindow`.
pub(super) fn load() {
    let mut functions = DpiFunctions::NONE;
    let user32 = unsafe { GetModuleHandleW(w!("user32.dll")) };
    if !user32.is_null() {
        functions.get_dpi_for_window = dll_function!(user32, s!("GetDpiForWindow"), GetDpiForWindow);
        functions.get_system_metrics_for_dpi = dll_function!(user32, s!("GetSystemMetricsForDpi"), GetSystemMetricsForDpi);
        functions.adjust_window_rect_ex_for_dpi = dll_function!(user32, s!("AdjustWindowRectExForDpi"), AdjustWindowRectExForDpi);
        functions.set_thread_dpi_awareness_context = dll_function!(user32, s!("SetThreadDpiAwarenessContext"), SetThreadDpiAwarenessContext);
        functions.get_window_dpi_awareness_context = dll_function!(user32, s!("GetWindowDpiAwarenessContext"), GetWindowDpiAwarenessContext);
        functions.are_dpi_awareness_contexts_equal = dll_function!(user32, s!("AreDpiAwarenessContextsEqual"), AreDpiAwarenessContextsEqual);
    }
    let get_dpi_for_system = if user32.is_null() { None } else { dll_function!(user32, s!("GetDpiForSystem"), GetDpiForSystem) };
    functions.system_dpi = match get_dpi_for_system {
        Some(get_dpi_for_system) => unsafe { get_dpi_for_system() },
        None => unsafe {
            let hdc_measure = CreateCompatibleDC(std::ptr::null_mut());
            let dpi = GetDeviceCaps(hdc_measure, LOGPIXELSY as i32) as u32;
            DeleteDC(hdc_measure);
            dpi
        },
    };

    let shcore = unsafe { LoadLibraryExW(w!("shcore.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if !shcore.is_null() {
        functions.get_scale_factor_for_monitor = dll_function!(shcore, s!("GetScaleFactorForMonitor"), GetScaleFactorForMonitor);
        functions.get_dpi_for_monitor = dll_function!(shcore, s!("GetDpiForMonitor"), GetDpiForMonitor);
        functions.shcore = shcore.expose_provenance();
    }
    // Starting twice must not hold shcore.dll twice.
    unload();
    set_functions(functions);
}

/// `ReleaseLibrary(hDLLShcore)`. The functions of the library are forgotten with it; the
/// original keeps calling them.
pub(super) fn unload() {
    let mut functions = functions();
    if functions.shcore != 0 {
        unsafe { FreeLibrary(std::ptr::with_exposed_provenance_mut(functions.shcore)) };
        functions.shcore = 0;
        functions.get_scale_factor_for_monitor = None;
        functions.get_dpi_for_monitor = None;
        set_functions(functions);
    }
}

/// `MonitorFromWindowHandleScaling`: the monitor a window is on, even when the system
/// scales the window's GDI drawing.
pub fn monitor_from_window_handle_scaling(hwnd: HWND) -> HMONITOR {
    let Some(set_thread_dpi_awareness_context) = functions().set_thread_dpi_awareness_context else {
        return unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    };
    // Temporarily switching to PerMonitorV2 to retrieve correct monitor via MonitorFromRect() in case of active GDI scaling.
    unsafe {
        let old_context = set_thread_dpi_awareness_context(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        debug_assert!(!old_context.is_null());
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect);
        let monitor = monitor_from_rect(&rect);
        set_thread_dpi_awareness_context(old_context);
        monitor
    }
}

/// `GetDeviceScaleFactorWhenGdiScalingActive`: 1 unless the system scales the window's
/// GDI drawing.
pub fn get_device_scale_factor_when_gdi_scaling_active(hwnd: HWND) -> f32 {
    let functions = functions();
    if let (Some(are_equal), Some(get_context), Some(get_scale_factor)) =
        (functions.are_dpi_awareness_contexts_equal, functions.get_window_dpi_awareness_context, functions.get_scale_factor_for_monitor)
        && unsafe { are_equal(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED, get_context(hwnd)) } != 0
    {
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) }; // Scale factor applies to entire (root) window.
        let monitor = monitor_from_window_handle_scaling(root);
        let mut device_scale_factor = 0;
        if unsafe { get_scale_factor(monitor, &mut device_scale_factor) } == S_OK {
            return device_scale_factor as f32 / 100.0;
        }
    }
    1.0
}

/// `DpiForWindow`.
pub fn dpi_for_window(hwnd: HWND) -> u32 {
    let functions = functions();
    if let Some(get_dpi_for_window) = functions.get_dpi_for_window {
        return unsafe { get_dpi_for_window(hwnd) };
    }
    if let Some(get_dpi_for_monitor) = functions.get_dpi_for_monitor {
        const MDT_EFFECTIVE_DPI: i32 = 0;
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let (mut dpi_x, mut dpi_y) = (0, 0);
        if unsafe { get_dpi_for_monitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } == S_OK {
            return dpi_y;
        }
    }
    functions.system_dpi
}

/// `SystemMetricsForDpi`.
pub fn system_metrics_for_dpi(index: SYSTEM_METRICS_INDEX, dpi: u32) -> i32 {
    let functions = functions();
    if let Some(get_system_metrics_for_dpi) = functions.get_system_metrics_for_dpi {
        return unsafe { get_system_metrics_for_dpi(index, dpi) };
    }
    let value = unsafe { GetSystemMetrics(index) };
    if dpi == functions.system_dpi { value } else { unsafe { MulDiv(value, dpi as i32, functions.system_dpi as i32) } }
}

/// `AdjustWindowRectForDpi`: grow a client area to the window around it.
pub fn adjust_window_rect_for_dpi(rect: &mut RECT, style: u32, dpi: u32) {
    if let Some(adjust_window_rect_ex_for_dpi) = functions().adjust_window_rect_ex_for_dpi {
        unsafe { adjust_window_rect_ex_for_dpi(rect, style, 0, WS_EX_WINDOWEDGE, dpi) };
    } else {
        unsafe { AdjustWindowRectEx(rect, style, 0, WS_EX_WINDOWEDGE) };
    }
}
