//! WM_PAINT, WM_SIZE and what Direct2D needs around them. `seam::RenderTargets` has the
//! objects; here is when they are made, resized, presented and dropped.

use std::ptr;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRectRgnIndirect, DeleteObject, GetDC, GetDeviceCaps, GetUpdateRgn, ReleaseDC, ValidateRect, BITSPIXEL, HDC, HRGN,
    LOGPIXELSX, LOGPIXELSY, NULLREGION, PLANES, RGN_DIFF, TECHNOLOGY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClientRect, GA_ROOT, SPI_GETFONTSMOOTHINGCONTRAST};

use super::seam::{DrawResult, TargetRequest, WindowTargetProperties};
use super::{system, ScintillaWin};
use crate::sci::editor::PaintState;
use crate::sci::geometry::PRectangle;
use crate::sci::scintilla_types::Technology;
use crate::sci::win32::dpi::{get_device_scale_factor_when_gdi_scaling_active, monitor_from_window_handle_scaling};
use crate::sci::win32::{prectangle_from_rect, rect_from_prectangle, size_of_rect, Painter, DPI_DEFAULT};

fn client_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect) };
    rect
}

/// `GetSizeUFromRect`.
fn scaled_size(rc: &RECT, scale_factor: i32) -> (u32, u32) {
    let size = size_of_rect(*rc);
    (size.cx.wrapping_mul(scale_factor) as u32, size.cy.wrapping_mul(scale_factor) as u32)
}

/// A region that is deleted when it is not needed any more.
struct Region(HRGN);

impl Drop for Region {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DeleteObject(self.0) };
        }
    }
}

/// `BoundsContains`.
fn bounds_contain(rc_bounds: PRectangle, rgn_bounds: HRGN, rc_check: PRectangle) -> bool {
    if rc_check.empty() {
        return true;
    }
    if !rc_bounds.contains_rectangle(rc_check) {
        return false;
    }
    if rgn_bounds.is_null() {
        return true;
    }
    // In bounding rectangle so check more accurately using region
    unsafe {
        let check = Region(CreateRectRgnIndirect(&rect_from_prectangle(rc_check)));
        let difference = Region(CreateRectRgn(0, 0, 0, 0));
        check.0.is_null() || difference.0.is_null() || CombineRgn(difference.0, check.0, rgn_bounds, RGN_DIFF) == NULLREGION
    }
}

/// Whether the technology draws on a device context of GDI.
fn uses_device_context(technology: Technology) -> bool {
    technology == Technology::Default || technology == Technology::DirectWriteDC
}

impl ScintillaWin {
    /// The override of `PaintContains`.
    pub(super) fn is_being_painted(&self, rc: PRectangle) -> bool {
        self.base.paint_state.get() != PaintState::Painting || bounds_contain(self.base.rc_paint.get(), self.rgn_update.get(), rc)
    }

    /// `WndPaint`: WM_PAINT.
    pub(super) fn wnd_paint(&self) {
        let base = &self.base;
        base.paint_state.set(PaintState::Painting);

        let region = Region(unsafe { CreateRectRgn(0, 0, 0, 0) });
        unsafe { GetUpdateRgn(self.main_hwnd(), region.0, 0) };
        let outer_region = self.rgn_update.replace(region.0);
        {
            let painter = Painter::new(self.main_hwnd());
            base.rc_paint.set(prectangle_from_rect(painter.paint_struct().rcPaint));
            let rc_client = base.get_client_rectangle();
            base.painting_all_text.set(bounds_contain(base.rc_paint.get(), region.0, rc_client));
            if !self.paint_dc(painter.paint_struct().hdc) {
                base.paint_state.set(PaintState::Abandoned);
            }
        }
        self.rgn_update.set(outer_region);
        drop(region);
        if base.paint_state.get() == PaintState::Abandoned {
            // Painting area was insufficient to cover new styling or brace highlight positions
            self.full_paint();
            unsafe { ValidateRect(self.main_hwnd(), ptr::null()) };
        }
        base.paint_state.set(PaintState::NotPainting);
    }

    /// `FullPaint`: redraw all of text area. This paint will not be abandoned.
    fn full_paint(&self) {
        if uses_device_context(self.base.technology.get()) {
            let hdc = unsafe { GetDC(self.main_hwnd()) };
            self.full_paint_dc(hdc);
            unsafe { ReleaseDC(self.main_hwnd(), hdc) };
        } else {
            self.full_paint_dc(ptr::null_mut());
        }
    }

    /// `FullPaintDC`: redraw all of text area on the specified DC.
    /// This paint will not be abandoned.
    pub(super) fn full_paint_dc(&self, hdc: HDC) {
        let base = &self.base;
        base.paint_state.set(PaintState::Painting);
        base.rc_paint.set(base.get_client_rectangle());
        base.painting_all_text.set(true);
        self.paint_dc(hdc);
        base.paint_state.set(PaintState::NotPainting);
    }

    /// `PaintDC`. False when the target was lost, so that nothing can be seen.
    fn paint_dc(&self, hdc: HDC) -> bool {
        let base = &self.base;
        if base.technology.get() == Technology::Default {
            if let Some(mut surface) = base.create_drawing_surface(hdc, None) {
                base.paint(&mut *surface, base.rc_paint.get());
                surface.release();
            }
            return true;
        }

        // refresh_style_data may set scroll bars and resize the window.
        // Avoid issues resizing inside paint when calling ResizeBuffers
        // with committed resources by refreshing the style data first.
        base.refresh_style_data();

        self.ensure_render_target(hdc);
        let Some(target) = self.targets.target() else {
            return true;
        };
        let Some(mut surface) = base.create_drawing_surface(target.surface_id(), None) else {
            return true;
        };
        self.targets.set_rendering_params(&mut *surface);
        target.begin_draw();
        base.paint(&mut *surface, base.rc_paint.get());
        surface.release();
        drop(surface);
        if target.end_draw() == DrawResult::RecreateTarget {
            self.drop_render_target();
            return false;
        }
        if base.technology.get() == Technology::DirectWrite1 && self.targets.has_swap_chain() && !self.targets.present() {
            self.drop_render_target();
            return false;
        }
        true
    }

    /// `EnsureRenderTarget`.
    fn ensure_render_target(&self, hdc: HDC) {
        if !self.targets_valid.get() {
            self.drop_render_target();
            self.targets_valid.set(true);
        }
        if self.targets.target().is_none() {
            self.create_render_target();
            // Pixmaps were created to be compatible with previous render target so
            // need to be recreated.
            self.base.drop_graphics();
        }

        // DC RenderTarget needs binding
        if self.base.technology.get() == Technology::DirectWriteDC && !self.targets.bind_dc(hdc, &client_rect(self.main_hwnd())) {
            self.drop_render_target();
        }
    }

    /// `CreateRenderTarget`.
    fn create_render_target(&self) {
        let hwnd = self.main_hwnd();
        self.targets.create(match self.base.technology.get() {
            Technology::DirectWriteDC => TargetRequest::DeviceContextOfGdi,
            Technology::DirectWrite1 => TargetRequest::SwapChain { hwnd },
            // DirectWrite or DirectWriteRetain
            _ => TargetRequest::Window(self.window_target_properties(hwnd)),
        });
    }

    fn window_target_properties(&self, hwnd: HWND) -> WindowTargetProperties {
        let scale_factor = self.integral_scale_factor();
        let (width, height) = scaled_size(&client_rect(hwnd), scale_factor);
        WindowTargetProperties {
            hwnd,
            width,
            height,
            dpi: DPI_DEFAULT * scale_factor as f32,
            retain_contents: self.base.technology.get() == Technology::DirectWriteRetain,
        }
    }

    /// `GetFirstIntegralMultipleDeviceScaleFactor`.
    fn integral_scale_factor(&self) -> i32 {
        self.device_scale_factor.get().ceil() as i32
    }

    /// `DropRenderTarget`.
    pub(super) fn drop_render_target(&self) {
        self.targets.release();
    }

    /// `UpdateRenderingParams`: the parameters for the monitor that the window is on.
    /// Whether there are new ones.
    pub(super) fn update_rendering_params(&self, force: bool) -> bool {
        let root = unsafe { GetAncestor(self.main_hwnd(), GA_ROOT) };
        let monitor = monitor_from_window_handle_scaling(root);
        if !force && monitor == self.current_monitor.get() && self.targets.has_rendering_params() {
            return false;
        }
        if !self.targets.update_rendering_params(monitor, &clear_type_gamma) {
            return false;
        }

        self.current_monitor.set(monitor);
        let device_scale_factor = get_device_scale_factor_when_gdi_scaling_active(root);
        if self.device_scale_factor.replace(device_scale_factor) != device_scale_factor {
            self.targets_valid.set(false);
        }
        true
    }

    /// WM_NCPAINT and WM_WINDOWPOSCHANGED: the window may be on another monitor.
    pub(super) fn window_moved(&self) {
        if self.base.technology.get() != Technology::Default && self.update_rendering_params(false) {
            self.reverse_arrow_cursor.invalidate();
            self.base.drop_graphics();
            self.base.redraw();
        }
    }

    /// `SizeWindow`: WM_SIZE.
    pub(super) fn size_window(&self) {
        self.rectangle_client.set(self.base.w_main.get_client_position());
        let technology = self.base.technology.get();
        let not_painting = self.base.paint_state.get() == PaintState::NotPainting;
        let mut resized = false;
        if matches!(technology, Technology::DirectWrite | Technology::DirectWriteRetain) && self.targets.has_window_target() {
            // May be able to just resize the HWND render target
            let (width, height) = scaled_size(&client_rect(self.main_hwnd()), self.integral_scale_factor());
            resized = self.targets.resize_window_target(width, height);
        }
        if technology == Technology::DirectWrite1 && self.targets.has_swap_chain() && self.targets.has_swap_chain_target() && not_painting {
            resized = self.targets.resize_swap_chain(self.main_hwnd());
        }
        if !resized {
            if not_painting {
                self.drop_render_target();
            } else {
                self.targets_valid.set(false);
            }
        }
        self.base.change_size();
    }

    /// `IsCompatibleDC`: whether what is drawn for the window can be drawn on a device
    /// context as well.
    pub(super) fn is_compatible_dc(&self, other: HDC) -> bool {
        unsafe {
            let hdc = GetDC(self.main_hwnd());
            let is_compatible = [TECHNOLOGY, LOGPIXELSY, LOGPIXELSX, BITSPIXEL, PLANES]
                .into_iter()
                .all(|index| GetDeviceCaps(hdc, index as i32) == GetDeviceCaps(other, index as i32));
            ReleaseDC(self.main_hwnd(), hdc);
            is_compatible
        }
    }

    /// `CTPaint`: WM_PAINT of the call tip.
    pub(super) fn paint_call_tip(&self, hwnd: HWND) {
        let painter = Painter::new(hwnd);
        let technology = self.base.technology.get();
        let mut surface = self.surfaces.allocate(technology);
        let mut target = None;
        if technology == Technology::Default {
            surface.init_drawing(painter.paint_struct().hdc, hwnd);
        } else {
            // Create a Direct2D render target.
            let Some(created) = self.targets.create_popup_target(&self.window_target_properties(hwnd)) else {
                surface.release();
                return;
            };
            surface.init_drawing(created.surface_id(), hwnd);
            created.begin_draw();
            target = Some(created);
        }
        surface.set_mode(self.base.model().current_surface_mode());
        self.targets.set_rendering_params(&mut *surface);
        self.base.ct_mut().paint_ct(&mut *surface);
        if let Some(target) = target {
            target.end_draw();
        }
        surface.release();
    }
}

/// The user's contrast for ClearType as a gamma, when it is in range.
fn clear_type_gamma() -> Option<f32> {
    const MIN_CONTRAST: u32 = 1000;
    const MAX_CONTRAST: u32 = 2200;
    let mut contrast = 0u32;
    let known = unsafe { system::system_parameters_info(SPI_GETFONTSMOOTHINGCONTRAST, 0, (&raw mut contrast).cast(), 0) } != 0;
    (known && (MIN_CONTRAST..=MAX_CONTRAST).contains(&contrast)).then(|| contrast as f32 / 1000.0)
}
