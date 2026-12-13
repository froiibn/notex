//! Render targets, and what ScintillaWin.cxx keeps of Direct2D for each window:
//! `RenderTargets`, `DirectDevice` with the swap chain, and `RenderingParams`.
//!
//! Windows may send messages to the editor while a target for its window is made, resized
//! or presented. No borrow is alive then, as the editor may ask for another target.

use std::cell::RefCell;
use std::rc::Rc;

use windows::core::{Interface, Result};
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, E_FAIL, HWND as ComHwnd, RECT as ComRect};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_ALPHA_MODE_UNKNOWN, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1Device, ID2D1DeviceContext, ID2D1HwndRenderTarget, ID2D1Image, ID2D1RenderTarget, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::DirectWrite::IDWriteRenderingParams1;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_PRESENT_PARAMETERS, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{HDC as ComHdc, HMONITOR as ComHmonitor};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{HDC, HMONITOR};

use super::direct2d::{self, Direct2d};
use super::{RenderingParams, SurfaceD2d};
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::win32::dpi::dpi_for_window;
use crate::sci::win32::scintilla_win::seam::{DrawResult, RenderTarget, RenderTargets, TargetRequest, WindowTargetProperties};
use crate::sci::win32::{DcTarget, DPI_DEFAULT};

fn target_properties(format: DXGI_FORMAT, alpha_mode: D2D1_ALPHA_MODE, dpi: f32) -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format, alphaMode: alpha_mode }, dpiX: dpi, dpiY: dpi, ..Default::default() }
}

/// `CreateDCRenderTarget` for 32 bit BGRA pixels. A resolution of 0 is that of the desktop.
fn create_dc_render_target(direct2d: &Direct2d, alpha_mode: D2D1_ALPHA_MODE, dpi: f32) -> Result<ID2D1DCRenderTarget> {
    unsafe { direct2d.d2d.CreateDCRenderTarget(&target_properties(DXGI_FORMAT_B8G8R8A8_UNORM, alpha_mode, dpi)) }
}

/// `CreateHwndRenderTarget`.
fn create_hwnd_render_target(properties: &WindowTargetProperties) -> Result<ID2D1HwndRenderTarget> {
    let direct2d = direct2d::load().ok_or(E_FAIL)?;
    let hwnd_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
        hwnd: ComHwnd(properties.hwnd),
        pixelSize: D2D_SIZE_U { width: properties.width, height: properties.height },
        presentOptions: if properties.retain_contents { D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS } else { D2D1_PRESENT_OPTIONS_NONE },
    };
    let properties = target_properties(DXGI_FORMAT_UNKNOWN, D2D1_ALPHA_MODE_UNKNOWN, properties.dpi);
    unsafe { direct2d.d2d.CreateHwndRenderTarget(&properties, &hwnd_properties) }
}

/// A target for a bitmap of GDI with premultiplied alpha: that of the list box
/// (`ListBoxX::AllocateBitMap`) and that of the cursor.
pub(super) fn create_bitmap_target(dpi: f32) -> Option<BitmapTarget> {
    create_dc_render_target(&direct2d::load()?, D2D1_ALPHA_MODE_PREMULTIPLIED, dpi).ok().map(BitmapTarget)
}

pub(super) struct BitmapTarget(pub ID2D1DCRenderTarget);

impl DcTarget for BitmapTarget {
    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool {
        bind_dc(&self.0, hdc, rc)
    }

    fn surface_id(&self) -> SurfaceId {
        self.0.as_raw()
    }

    fn begin_draw(&self) {
        unsafe { self.0.BeginDraw() };
    }

    fn end_draw(&self) -> bool {
        unsafe { self.0.EndDraw(None, None) }.is_ok()
    }
}

/// `SurfaceFactory::create_dc_target`.
pub fn create_dc_target(dpi: f32) -> Option<Box<dyn DcTarget>> {
    create_bitmap_target(dpi).map(|target| Box::new(target) as Box<dyn DcTarget>)
}

fn bind_dc(target: &ID2D1DCRenderTarget, hdc: HDC, rc: &RECT) -> bool {
    let rc = ComRect { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom };
    unsafe { target.BindDC(ComHdc(hdc), &rc) }.is_ok()
}

/// A target while something is drawn on it.
struct DrawingTarget(ID2D1RenderTarget);

impl RenderTarget for DrawingTarget {
    fn surface_id(&self) -> SurfaceId {
        self.0.as_raw()
    }

    fn begin_draw(&self) {
        unsafe { self.0.BeginDraw() };
    }

    fn end_draw(&self) -> DrawResult {
        match unsafe { self.0.EndDraw(None, None) } {
            Err(error) if error.code() == D2DERR_RECREATE_TARGET => DrawResult::RecreateTarget,
            _ => DrawResult::Finished,
        }
    }
}

/// The one of the targets of `RenderTargets` that there is.
#[derive(Clone)]
enum Target {
    Hwnd(ID2D1HwndRenderTarget),
    Dc(ID2D1DCRenderTarget),
    SwapChain(ID2D1DeviceContext),
}

impl Target {
    fn drawing(&self) -> ID2D1RenderTarget {
        match self {
            Self::Hwnd(target) => (**target).clone(),
            Self::Dc(target) => (**target).clone(),
            Self::SwapChain(target) => (**target).clone(),
        }
    }
}

/// `DirectDevice`: these resources are device-dependent but not window-dependent.
#[derive(Clone)]
struct DirectDevice {
    direct3d: ID3D11Device,
    direct2d: ID2D1Device,
    dxgi: IDXGIDevice,
}

impl DirectDevice {
    /// `CreateDevice`.
    fn new() -> Result<Self> {
        let factories = direct2d::load().ok_or(E_FAIL)?;
        let direct3d = direct2d::create_d3d().ok_or(E_FAIL)?;
        let dxgi: IDXGIDevice = direct3d.cast()?;
        let direct2d = unsafe { factories.d2d.CreateDevice(&dxgi) }?;
        Ok(Self { direct3d, direct2d, dxgi })
    }

    /// Whether nothing can be drawn with it any more, such as after an update of the driver.
    fn is_lost(&self) -> bool {
        unsafe { self.direct3d.GetDeviceRemovedReason() }.is_err()
    }

    /// `CreateSwapChain` without the back buffer.
    fn create_swap_chain(&self, hwnd: HWND) -> Result<IDXGISwapChain1> {
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            // As large as the window
            ..Default::default()
        };
        unsafe {
            let factory: IDXGIFactory2 = self.dxgi.GetAdapter()?.GetParent()?;
            factory.CreateSwapChainForHwnd(&self.direct3d, ComHwnd(hwnd), &description, None, None)
        }
    }
}

/// `SetBackBuffer`: draw on the buffer that the swap chain shows next.
fn set_back_buffer(context: &ID2D1DeviceContext, swap_chain: &IDXGISwapChain1, hwnd: HWND) -> Result<()> {
    let dpi = dpi_for_window(hwnd) as f32;
    // Direct2D bitmap linked to Direct3D texture through DXGI back buffer
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        // No colour context, so there is none to release.
        ..Default::default()
    };
    unsafe {
        let back_buffer: IDXGISurface = swap_chain.GetBuffer(0)?;
        let bitmap = context.CreateBitmapFromDxgiSurface(&back_buffer, Some(&properties))?;
        context.SetTarget(&bitmap);
    }
    Ok(())
}

/// What a window of the editor keeps of Direct2D.
#[derive(Default)]
pub struct WindowTargets {
    target: RefCell<Option<Target>>,
    device: RefCell<Option<DirectDevice>>,
    swap_chain: RefCell<Option<IDXGISwapChain1>>,
    rendering_params: Rc<RenderingParams>,
}

impl WindowTargets {
    fn target_in_use(&self) -> Option<Target> {
        self.target.borrow().clone()
    }

    fn swap_chain_in_use(&self) -> Option<IDXGISwapChain1> {
        self.swap_chain.borrow().clone()
    }

    /// `Create3D`: the device of this window, made when there is none.
    fn device(&self) -> Result<DirectDevice> {
        let device = self.device.borrow().clone();
        if let Some(device) = device.filter(|device| !device.is_lost()) {
            return Ok(device);
        }
        self.release();
        drop(self.swap_chain.take());
        drop(self.device.take());
        let device = DirectDevice::new()?;
        self.device.replace(Some(device.clone()));
        Ok(device)
    }

    fn create_swap_chain_target(&self, hwnd: HWND) -> Result<ID2D1DeviceContext> {
        let device = self.device()?;
        let context = unsafe { device.direct2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }?;
        // Only one swap chain can draw on a window.
        drop(self.swap_chain.take());
        let swap_chain = device.create_swap_chain(hwnd)?;
        set_back_buffer(&context, &swap_chain, hwnd)?;
        self.swap_chain.replace(Some(swap_chain));
        Ok(context)
    }

    fn create_target(&self, request: TargetRequest) -> Result<Target> {
        match request {
            TargetRequest::DeviceContextOfGdi => {
                let direct2d = direct2d::load().ok_or(E_FAIL)?;
                create_dc_render_target(&direct2d, D2D1_ALPHA_MODE_IGNORE, DPI_DEFAULT).map(Target::Dc)
            }
            TargetRequest::SwapChain { hwnd } => self.create_swap_chain_target(hwnd).map(Target::SwapChain),
            TargetRequest::Window(properties) => create_hwnd_render_target(&properties).map(Target::Hwnd),
        }
    }
}

impl RenderTargets for WindowTargets {
    fn load(&self) -> bool {
        direct2d::load().is_some()
    }

    fn update_rendering_params(&self, monitor: HMONITOR, gamma: &dyn Fn() -> Option<f32>) -> bool {
        let Some(Direct2d { dwrite, .. }) = direct2d::load() else {
            return false;
        };
        let Ok(params) = (unsafe { dwrite.CreateMonitorRenderingParams(ComHmonitor(monitor)) }) else {
            return false;
        };
        let params = params.cast::<IDWriteRenderingParams1>().ok();
        let custom = params.as_ref().and_then(|params| {
            let gamma = gamma()?;
            unsafe {
                dwrite.CreateCustomRenderingParams(
                    gamma,
                    params.GetEnhancedContrast(),
                    params.GetGrayscaleEnhancedContrast(),
                    params.GetClearTypeLevel(),
                    params.GetPixelGeometry(),
                    params.GetRenderingMode(),
                )
            }
            .ok()
        });
        self.rendering_params.default.replace(params);
        self.rendering_params.custom.replace(custom);
        true
    }

    fn has_rendering_params(&self) -> bool {
        self.rendering_params.default.borrow().is_some()
    }

    fn set_rendering_params(&self, surface: &mut dyn Surface) {
        if let Some(surface) = SurfaceD2d::from_surface(surface) {
            surface.rendering_params = Some(Rc::clone(&self.rendering_params));
        }
    }

    fn create(&self, request: TargetRequest) {
        let target = self.create_target(request).ok();
        drop(self.target.replace(target));
    }

    fn target(&self) -> Option<Rc<dyn RenderTarget>> {
        self.target_in_use().map(|target| Rc::new(DrawingTarget(target.drawing())) as Rc<dyn RenderTarget>)
    }

    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool {
        match self.target_in_use() {
            Some(Target::Dc(target)) => bind_dc(&target, hdc, rc),
            _ => true,
        }
    }

    fn release(&self) {
        drop(self.target.take());
    }

    fn has_window_target(&self) -> bool {
        matches!(*self.target.borrow(), Some(Target::Hwnd(_)))
    }

    fn resize_window_target(&self, width: u32, height: u32) -> bool {
        match self.target_in_use() {
            Some(Target::Hwnd(target)) => unsafe { target.Resize(&D2D_SIZE_U { width, height }) }.is_ok(),
            _ => false,
        }
    }

    fn has_swap_chain(&self) -> bool {
        self.swap_chain.borrow().is_some()
    }

    fn has_swap_chain_target(&self) -> bool {
        matches!(*self.target.borrow(), Some(Target::SwapChain(_)))
    }

    fn present(&self) -> bool {
        self.swap_chain_in_use().is_some_and(|swap_chain| unsafe { swap_chain.Present1(1, DXGI_PRESENT(0), &DXGI_PRESENT_PARAMETERS::default()) }.is_ok())
    }

    fn resize_swap_chain(&self, hwnd: HWND) -> bool {
        let (Some(Target::SwapChain(context)), Some(swap_chain)) = (self.target_in_use(), self.swap_chain_in_use()) else {
            return false;
        };
        let resized = unsafe {
            // ResizeBuffers fails if bitmap still owned by swap chain
            context.SetTarget(None::<&ID2D1Image>);
            swap_chain.ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))
        };
        resized.and_then(|()| set_back_buffer(&context, &swap_chain, hwnd)).is_ok()
    }

    fn create_popup_target(&self, properties: &WindowTargetProperties) -> Option<Rc<dyn RenderTarget>> {
        let target = create_hwnd_render_target(properties).ok()?;
        Some(Rc::new(DrawingTarget((*target).clone())))
    }
}
