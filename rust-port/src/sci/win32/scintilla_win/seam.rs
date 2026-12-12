//! What ScintillaWin.cxx does through COM, as traits to be implemented elsewhere:
//! Direct2D render targets with their devices and swap chains, the Hanja dictionary of the
//! Korean input method, and OLE drag and drop. Nothing here says how COM is bound, and
//! nothing in this module implements a trait except for tests.
//!
//! Everything that does not need an interface pointer is on this side: when a target is
//! made, dropped, resized or drawn to (`painting`), and what a drop target, drop source or
//! data object answers (`drag_drop`).
//!
//! All methods take `&self` and may be called again while one of them runs: painting
//! tells the application, and OLE dispatches messages while something is dragged.

use std::rc::Rc;

use windows_sys::core::HRESULT;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{HDC, HMONITOR};
use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM};

use super::ScintillaWin;
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::win32::SurfaceFactory;

/// What each editor window gets when it is created. Given with the registration of the
/// window classes, as windows can be created on any thread.
pub trait PlatformServices: Send + Sync {
    /// `Surface::Allocate`, for the editor, its completion list and its call tip.
    fn surfaces(&self) -> Rc<dyn SurfaceFactory>;
    /// The Direct2D state of one window.
    fn render_targets(&self) -> Box<dyn RenderTargets>;
    fn hanja_dictionary(&self) -> Rc<dyn HanjaDictionary>;
    fn drag_and_drop(&self) -> Rc<dyn DragAndDrop>;
}

/// The size and resolution of a target that draws on a window (`CreateHwndRenderTarget`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowTargetProperties {
    pub hwnd: HWND,
    /// Physical pixels.
    pub width: u32,
    pub height: u32,
    /// Both horizontal and vertical.
    pub dpi: f32,
    /// `D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS`.
    pub retain_contents: bool,
}

/// Which render target a technology needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetRequest {
    /// `DirectWriteDC`: draws on a device context that is bound before each painting.
    /// 32 bit BGRA pixels whose alpha is ignored, at 96 DPI.
    DeviceContextOfGdi,
    /// `DirectWrite1`: an `ID2D1DeviceContext` of the window's Direct3D device, which
    /// `Create3D` makes first if there is none, drawing on a swap chain for this window
    /// (`CreateSwapChain` and `SetBackBuffer`).
    SwapChain { hwnd: HWND },
    /// `DirectWrite` and `DirectWriteRetain`.
    Window(WindowTargetProperties),
}

/// What became of drawing (`EndDraw`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawResult {
    /// Also for errors that the original does not look at.
    Finished,
    /// `D2DERR_RECREATE_TARGET`: the device was lost.
    RecreateTarget,
}

/// `ID2D1RenderTarget`, as far as painting uses it itself. It is counted because an
/// application may make the editor drop its targets while one of them is drawn to; the
/// original then ends the drawing of a target that no longer exists.
pub trait RenderTarget {
    /// The target as the drawing context of `Surface::init_drawing`.
    fn surface_id(&self) -> SurfaceId;
    fn begin_draw(&self);
    fn end_draw(&self) -> DrawResult;
}

/// The Direct2D objects of one window: `RenderTargets`, `DirectDevice`, the swap chain and
/// `RenderingParams`. There is at most one target.
pub trait RenderTargets {
    /// `LoadD2D`: whether Direct2D and DirectWrite can be used.
    fn load(&self) -> bool;

    /// The second half of `UpdateRenderingParams`: make the rendering parameters for a
    /// monitor (`CreateMonitorRenderingParams`), and where the system's contrast for
    /// ClearType is in range also a copy of them with `gamma`
    /// (`CreateCustomRenderingParams`). `gamma` is only asked for after the first succeeded.
    /// Returns false when there are none for the monitor; the old ones are kept then.
    fn update_rendering_params(&self, monitor: HMONITOR, gamma: &dyn Fn() -> Option<f32>) -> bool;
    /// Whether the parameters for a monitor were made, `defaultRenderingParams`.
    fn has_rendering_params(&self) -> bool;
    /// `ISetRenderingParams::SetRenderingParams` for a surface that has it.
    fn set_rendering_params(&self, surface: &mut dyn Surface);

    /// `CreateRenderTarget`. `target` gives the result; there is none after a failure.
    fn create(&self, request: TargetRequest);
    fn target(&self) -> Option<Rc<dyn RenderTarget>>;
    /// `BindDC` of the target for GDI device contexts. True without one.
    fn bind_dc(&self, hdc: HDC, rc: &RECT) -> bool;
    /// `RenderTargets::Release`. The device and the swap chain stay, as in the original.
    fn release(&self);

    /// Whether there is a target made from `TargetRequest::Window`.
    fn has_window_target(&self) -> bool;
    /// `ID2D1HwndRenderTarget::Resize`. Whether it succeeded.
    fn resize_window_target(&self, width: u32, height: u32) -> bool;

    /// Whether there is a swap chain. It outlives its target until the next one is made.
    fn has_swap_chain(&self) -> bool;
    /// Whether there is a target made from `TargetRequest::SwapChain`.
    fn has_swap_chain_target(&self) -> bool;
    /// `Present1` with an interval of 1. Whether it succeeded.
    fn present(&self) -> bool;
    /// `SetTarget(nullptr)`, `ResizeBuffers` and `SetBackBuffer`. Whether all succeeded.
    fn resize_swap_chain(&self, hwnd: HWND) -> bool;

    /// A target for one painting of the call tip, separate from the window's own.
    fn create_popup_target(&self, properties: &WindowTargetProperties) -> Option<Rc<dyn RenderTarget>>;
}

/// `HanjaDict` of HanjaDic.cxx: the dictionary of the Korean input method.
pub trait HanjaDictionary {
    /// `GetHangulOfHanja`: replace each Hanja by its reading. Returns whether any was.
    fn get_hangul_of_hanja(&self, text: &mut Vec<u16>) -> bool;
}

/// The functions of ole32.dll that take or call interfaces of the editor.
pub trait DragAndDrop {
    /// `OleInitialize`. Whether it succeeded, so that `uninitialise` is due.
    fn initialise(&self) -> bool;
    /// `OleUninitialize`.
    fn uninitialise(&self);

    /// `RegisterDragDrop` with an `IDropTarget` that forwards to `window`'s `drag_enter`,
    /// `drag_over`, `drag_leave` and `drop_data`. The implementation keeps a weak reference:
    /// OLE may hold the interface longer than the window exists.
    fn register(&self, hwnd: HWND, window: &Rc<ScintillaWin>);
    /// `RevokeDragDrop`.
    fn revoke(&self, hwnd: HWND);

    /// `DoDragDrop` with an `IDropSource` that answers with `query_continue_drag` and
    /// `give_feedback`, and an `IDataObject` that answers with `window`'s `query_get_data`,
    /// `get_data` and the other functions of `drag_drop`. Returns the result and the effect.
    fn do_drag_drop(&self, window: &Rc<ScintillaWin>, allowed_effects: u32) -> (HRESULT, u32);
}

/// The part of `IDataObject` that dropping uses.
pub trait DroppedData {
    fn query_get_data(&self, format: &FORMATETC) -> HRESULT;
    /// `GetData`. The caller releases the medium with `ReleaseStgMedium`.
    fn get_data(&self, format: &FORMATETC) -> Result<STGMEDIUM, HRESULT>;
}
