//! Test help for the Win32 platform: a desktop of its own, so that windows do not take
//! the focus or the mouse from the user, and answers in place of the real screen.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{E_FAIL, GENERIC_ALL, HWND, LPARAM, LRESULT, POINT, RECT, S_OK, WPARAM};
use windows_sys::Win32::Graphics::Gdi::HMONITOR;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, SetThreadDesktop};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
};

use super::dpi;

/// Answers for `screen`. What is `None` or empty is asked of the system.
#[derive(Default, Clone)]
pub struct FakeScreen {
    pub cursor: Option<POINT>,
    pub monitors: Vec<FakeMonitor>,
    /// The registry values the user has, by name.
    pub settings: Option<Vec<(&'static str, u32)>>,
}

#[derive(Clone, Copy)]
pub struct FakeMonitor {
    pub bounds: RECT,
    pub work: RECT,
}

impl FakeScreen {
    /// The monitor with the largest part of a rectangle, or else the nearest one.
    pub fn monitor_from_rect(&self, rc: &RECT) -> Option<HMONITOR> {
        // A negative score is a distance.
        let score = |bounds: &RECT| {
            let width = i64::from(rc.right.min(bounds.right)) - i64::from(rc.left.max(bounds.left));
            let height = i64::from(rc.bottom.min(bounds.bottom)) - i64::from(rc.top.max(bounds.top));
            if width > 0 && height > 0 { width * height } else { width.min(0) + height.min(0) - 1 }
        };
        let mut best: Option<(usize, i64)> = None;
        for (i, monitor) in self.monitors.iter().enumerate() {
            let score = score(&monitor.bounds);
            if best.is_none_or(|(_, highest)| score > highest) {
                best = Some((i, score));
            }
        }
        best.map(|(i, _)| ptr::without_provenance_mut(i + 1))
    }

    pub fn monitor_from_point(&self, pt: POINT) -> Option<HMONITOR> {
        self.monitor_from_rect(&RECT { left: pt.x, top: pt.y, right: pt.x.wrapping_add(1), bottom: pt.y.wrapping_add(1) })
    }

    /// `Some(None)` is a monitor that does not exist.
    pub fn work_area(&self, monitor: HMONITOR) -> Option<Option<RECT>> {
        if self.monitors.is_empty() {
            return None;
        }
        Some(monitor.addr().checked_sub(1).and_then(|i| self.monitors.get(i)).map(|monitor| monitor.work))
    }

    pub fn setting(&self, name: PCWSTR) -> Option<Option<u32>> {
        let settings = self.settings.as_ref()?;
        let same = |setting: &str| setting.encode_utf16().chain([0]).enumerate().all(|(i, unit)| unsafe { *name.add(i) } == unit);
        Some(settings.iter().find(|(setting, _)| same(setting)).map(|&(_, value)| value))
    }
}

thread_local! {
    static SCREEN: RefCell<FakeScreen> = RefCell::default();
}

pub(super) fn fake_screen<T>(answer: impl FnOnce(&FakeScreen) -> Option<T>) -> Option<T> {
    SCREEN.with_borrow(answer)
}

/// Change what the screen answers on this thread.
pub fn change_screen(change: impl FnOnce(&mut FakeScreen)) {
    SCREEN.with_borrow_mut(change);
}

/// Run a test on a thread whose windows are on a desktop of their own, which is never
/// shown. Panics of the test are passed on.
pub fn on_private_desktop(test: impl FnOnce() + Send + 'static) {
    let result = std::thread::spawn(move || {
        let desktop = unsafe { CreateDesktopW(w!("NoteXPlatformTest"), ptr::null(), ptr::null(), 0, GENERIC_ALL, ptr::null()) };
        assert!(!desktop.is_null(), "create a desktop: {}", std::io::Error::last_os_error());
        assert_ne!(unsafe { SetThreadDesktop(desktop) }, 0, "use the desktop: {}", std::io::Error::last_os_error());
        CloseLater(desktop, test).run();
    })
    .join();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// The desktop is closed after the test, and goes away with the last thread on it.
struct CloseLater<F>(*mut c_void, F);

impl<F: FnOnce()> CloseLater<F> {
    fn run(self) {
        (self.1)();
        unsafe { CloseDesktop(self.0) };
    }
}

/// What to change about the DPI functions after looking them up. 0 leaves them alone.
pub struct DpiOverride {
    /// The DPI of every window.
    pub window_dpi: u32,
    /// Every window is scaled by the system by this percentage; negative when the system
    /// cannot tell by how much.
    pub scale_percent: i32,
    /// A bit for each function that does not exist.
    pub missing: u32,
}

static WINDOW_DPI: AtomicU32 = AtomicU32::new(0);
static SCALE_PERCENT: AtomicI32 = AtomicI32::new(0);

/// Look the DPI functions up and change the answers. Returns the DPI of the system.
pub fn override_dpi(change: DpiOverride) -> u32 {
    unsafe extern "system" fn window_dpi(_: HWND) -> u32 {
        WINDOW_DPI.load(Ordering::Relaxed)
    }
    unsafe extern "system" fn always_equal(_: *mut c_void, _: *mut c_void) -> i32 {
        1
    }
    unsafe extern "system" fn scale_percent(_: HMONITOR, scale: *mut i32) -> i32 {
        let percent = SCALE_PERCENT.load(Ordering::Relaxed);
        unsafe { *scale = percent };
        if percent > 0 { S_OK } else { E_FAIL }
    }
    dpi::load();
    let mut functions = dpi::functions();
    if change.window_dpi != 0 {
        WINDOW_DPI.store(change.window_dpi, Ordering::Relaxed);
        functions.get_dpi_for_window = Some(window_dpi);
    }
    if change.scale_percent != 0 {
        SCALE_PERCENT.store(change.scale_percent, Ordering::Relaxed);
        functions.are_dpi_awareness_contexts_equal = Some(always_equal);
        functions.get_scale_factor_for_monitor = Some(scale_percent);
    }
    let missing = |bit: u32| change.missing & bit != 0;
    if missing(1) {
        functions.get_dpi_for_window = None;
    }
    if missing(2) {
        functions.get_dpi_for_monitor = None;
    }
    if missing(4) {
        functions.get_system_metrics_for_dpi = None;
    }
    if missing(8) {
        functions.adjust_window_rect_ex_for_dpi = None;
    }
    if missing(16) {
        functions.are_dpi_awareness_contexts_equal = None;
    }
    if missing(32) {
        functions.set_thread_dpi_awareness_context = None;
    }
    dpi::set_functions(functions);
    functions.system_dpi
}

unsafe extern "system" fn plain_wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// A window to own popups, destroyed when dropped.
pub struct ParentWindow(pub HWND);

impl ParentWindow {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        const CLASS: PCWSTR = w!("NoteXPlatformTestParent");
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let class = WNDCLASSW { lpfnWndProc: Some(plain_wnd_proc), hInstance: instance, lpszClassName: CLASS, ..Default::default() };
        let hwnd = unsafe {
            // Fails when the class exists, which is just as well.
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!(""),
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                width,
                height,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "create a window: {}", std::io::Error::last_os_error());
        Self(hwnd)
    }
}

impl Drop for ParentWindow {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}
