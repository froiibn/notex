// Rust port of the window side of Scintilla's Win32 platform layer: PlatWin.h,
// PlatWin.cxx and ListBox.cxx, and of its drawing: SurfaceGDI.cxx and SurfaceD2D.cxx.
// Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The Win32 implementations of the `Window`, `ListBox`, `Menu` and `Platform` contracts,
//! with the DPI, monitor, cursor, bitmap and code page helpers they share with the
//! window procedure of the editor, and that window itself (`scintilla_win`). Stage 5 of
//! `rust-port/CPP_REMOVAL_PLAN.md`: built and tested, not yet connected to the product.
//!
//! `surface_gdi` has the surface and the font for GDI, `surface_d2d` those for Direct2D, and
//! `surfaces` chooses between them. Whoever makes the windows passes them in, so that tests
//! can do without: the list box takes a `SurfaceFactory`, `Win32Platform` a `FontFactory`,
//! and `cursor::load_reverse_arrow_cursor` an optional Direct2D painter.
//! Fonts are handed around as `PlatformFont`, which wraps the platform's `FontWin`.
//!
//! Left out of the original files: `Platform::Assert`, `ShowAssertionPopUps`,
//! `DebugDisplay` and `DebugPrintf`, which do nothing or are never reached in a release
//! build, and the COM helpers of WinTypes.h.
//!
//! `hanja` and `ole` implement the dictionary and the drag and drop of `scintilla_win::seam`.
//!
//! Handles are the raw ones of `windows-sys`. A null handle is passed on to the system
//! where the original does so; the call then fails and gives the original's result.

pub mod bitmap;
pub mod cursor;
pub mod dpi;
pub mod hanja;
pub mod list_box;
pub mod ole;
pub mod platform;
pub mod scintilla_win;
mod screen;
pub mod surface_d2d;
pub mod surface_gdi;
pub mod surfaces;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
pub mod text;
pub mod window;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows_sys::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, GetSysColor, HDC, HFONT, PAINTSTRUCT, SYS_COLOR_INDEX};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, WHEEL_DELTA, WINDOW_LONG_PTR_INDEX};

use cursor::CursorHelper;

use super::geometry::{trunc_i32, ColourRGBA, PRectangle, Point};
use super::scintilla_types::{CharacterSet, Technology};
use super::surface::{Font, Surface, SurfaceId, WindowId};

/// `USER_DEFAULT_SCREEN_DPI`: the DPI at which a pixel is the unit of the design.
pub const USER_DEFAULT_SCREEN_DPI: u32 = 96;
/// `dpiDefault`.
pub const DPI_DEFAULT: f32 = USER_DEFAULT_SCREEN_DPI as f32;
/// `pointsPerInch`: used for defining font size with LOGFONT.
pub const POINTS_PER_INCH: i32 = 72;

/// `hinstPlatformRes`: the module that owns the window classes.
static PLATFORM_INSTANCE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

pub fn platform_instance() -> *mut c_void {
    PLATFORM_INSTANCE.load(Ordering::Relaxed)
}

/// `Platform_Initialise`: find the DPI functions and register the list box class.
/// Returns whether the class is registered by this call.
pub fn platform_initialise(instance: *mut c_void) -> bool {
    PLATFORM_INSTANCE.store(instance, Ordering::Relaxed);
    dpi::load();
    list_box::register()
}

/// `Platform_Finalise`.
pub fn platform_finalise(from_dll_main: bool) {
    if !from_dll_main {
        surface_d2d::direct2d::release();
        dpi::unload();
    }
    list_box::unregister();
}

/// `RectFromPRectangle`.
pub fn rect_from_prectangle(prc: PRectangle) -> RECT {
    RECT { left: trunc_i32(prc.left), top: trunc_i32(prc.top), right: trunc_i32(prc.right), bottom: trunc_i32(prc.bottom) }
}

/// `PRectangleFromRECT`.
pub const fn prectangle_from_rect(rc: RECT) -> PRectangle {
    PRectangle::from_ints(rc.left, rc.top, rc.right, rc.bottom)
}

/// `POINTFromPoint`.
pub fn win_point_from_point(pt: Point) -> POINT {
    POINT { x: trunc_i32(pt.x), y: trunc_i32(pt.y) }
}

/// `PointFromPOINT`.
pub const fn point_from_win_point(pt: POINT) -> Point {
    Point::from_ints(pt.x, pt.y)
}

/// `SizeOfRect`.
pub const fn size_of_rect(rc: RECT) -> SIZE {
    SIZE { cx: rc.right.wrapping_sub(rc.left), cy: rc.bottom.wrapping_sub(rc.top) }
}

/// `ColourFromSys`.
pub fn colour_from_sys(index: SYS_COLOR_INDEX) -> ColourRGBA {
    ColourRGBA::from_rgb(unsafe { GetSysColor(index) } as i32)
}

/// Where the platform's window classes keep the pointer to their object.
const OBJECT_INDEX: WINDOW_LONG_PTR_INDEX = 0;

/// `PointerFromWindow`.
pub fn pointer_from_window(hwnd: HWND) -> *mut c_void {
    ptr::with_exposed_provenance_mut(unsafe { GetWindowLongPtrW(hwnd, OBJECT_INDEX) } as usize)
}

/// `SetWindowPointer`.
pub fn set_window_pointer(hwnd: HWND, object: *const c_void) {
    unsafe { SetWindowLongPtrW(hwnd, OBJECT_INDEX, object.expose_provenance() as isize) };
}

/// `Painter`: handling of WM_PAINT that always ends the painting.
pub struct Painter {
    hwnd: HWND,
    ps: PAINTSTRUCT,
}

impl Painter {
    pub fn new(hwnd: HWND) -> Self {
        let mut ps = PAINTSTRUCT::default();
        unsafe { BeginPaint(hwnd, &mut ps) };
        Self { hwnd, ps }
    }

    pub fn paint_struct(&self) -> &PAINTSTRUCT {
        &self.ps
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        unsafe { EndPaint(self.hwnd, &self.ps) };
    }
}

/// `MouseWheelDelta`: collects wheel movement until it amounts to whole steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseWheelDelta {
    wheel_delta: i32,
}

impl MouseWheelDelta {
    /// `Accumulate`: add the movement in the `WPARAM` of a wheel message. Returns whether
    /// there is at least one whole step.
    pub fn accumulate(&mut self, wparam: WPARAM) -> bool {
        let delta = (wparam >> 16) as u16 as i16;
        self.wheel_delta = self.wheel_delta.wrapping_sub(i32::from(delta));
        self.wheel_delta.wrapping_abs() >= WHEEL_DELTA as i32
    }

    /// `Actions`: take the whole steps, positive towards the user.
    pub fn actions(&mut self) -> i32 {
        let actions = self.wheel_delta / WHEEL_DELTA as i32;
        self.wheel_delta %= WHEEL_DELTA as i32;
        actions
    }
}

/// `FontWin`: both GDI and DirectWrite can produce an HFONT for use in list boxes.
pub trait FontWin: Font {
    /// `HFont`: a new GDI font that belongs to the caller, who deletes it.
    fn h_font(&self) -> HFONT;
    fn duplicate(&self) -> Box<dyn FontWin>;
    fn get_character_set(&self) -> CharacterSet;
}

/// The font type of this platform. Every font it allocates is one of these, so that a
/// `&dyn Font` can be turned back into a `FontWin` (the original's `dynamic_cast`).
pub struct PlatformFont(pub Box<dyn FontWin>);

impl Font for PlatformFont {}

/// The platform's font behind a font of the drawing contract, if it is one.
pub fn font_win(font: Option<&dyn Font>) -> Option<&dyn FontWin> {
    let font: &dyn std::any::Any = font?;
    font.downcast_ref::<PlatformFont>().map(|font| &*font.0)
}

/// The surfaces of the platform, supplied by whoever draws.
///
/// A surface must not call back into the window or list box that it draws.
pub trait SurfaceFactory {
    /// `Surface::Allocate`.
    fn allocate(&self, technology: Technology) -> Box<dyn Surface>;
    /// `LoadD2D` and `CreateDCRenderTarget`: a Direct2D target for 32 bit premultiplied
    /// BGRA bitmaps at the given DPI. Asked for only when the technology is not
    /// `Technology::Default`; `None` when Direct2D is not available.
    fn create_dc_target(&self, dpi: f32) -> Option<Box<dyn DcTarget>>;
    /// `CursorHelper::DrawD2D`: the `cursor::CursorPainter` for the reverse arrow. Without
    /// Direct2D it draws nothing and returns false.
    fn paint_arrow(&self, _helper: &CursorHelper, _fill_colour: COLORREF, _stroke_colour: COLORREF) -> bool {
        false
    }
}

/// `DCRenderTarget`: a Direct2D target that draws on a GDI device context.
pub trait DcTarget {
    /// `BindDC`. Returns whether it succeeded.
    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool;
    /// The target as the drawing context of `Surface::init_drawing`.
    fn surface_id(&self) -> SurfaceId;
    fn begin_draw(&self);
    /// `EndDraw`. Returns whether the drawing succeeded.
    fn end_draw(&self) -> bool;
}

/// A window handle as the contract of `Window` passes it.
pub const fn hwnd_from_window_id(wid: WindowId) -> HWND {
    wid
}
