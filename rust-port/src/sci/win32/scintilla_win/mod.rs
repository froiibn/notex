// Rust port of Scintilla's ScintillaWin.h, ScintillaWin.cxx and ScintillaDLL.cxx: the
// Windows specific subclass of ScintillaBase.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The editor window: `ScintillaBase` behind a window procedure, with the mouse, the
//! keyboard, the input method, scroll bars, timers, the clipboard, the system caret and
//! painting of Windows. The original is split here by topic, one file each; this file holds
//! the state.
//!
//! # What is left out
//!
//! Whatever needs an interface pointer: Direct2D, DirectWrite and DXGI, the Hanja
//! dictionary, and the interfaces of OLE drag and drop. `seam` has a trait for each, which
//! `surface_d2d`, `hanja` and `ole` beside this module implement, and `painting` and
//! `drag_drop` all the decisions around them.
//!
//! # Lifetime
//!
//! The window owns its `ScintillaWin`: the slot of the window has a counted reference,
//! which WM_NCDESTROY gives up, and the call tip's window has one of its own. Each run of a
//! window procedure and each direct call holds another until it returns, so an application
//! may destroy the window from any notification. The original deletes the object under the
//! functions that are still running.
//!
//! # Re-entrancy
//!
//! The rules of `editor` and `scintilla_base` apply: all state here is in `Cell`s, and no
//! borrow of theirs is alive across a call that can reach the application. Nearly every
//! function of user32 can, as it sends messages to this window or its parent.
//!
//! # Errors
//!
//! `wnd_proc` is the only place where an error ends: it becomes `error_status` and the
//! message returns 0, also for the messages that the editor sends itself, as the original
//! catches exceptions there.
//!
//! # Differences from the original
//!
//! - Text on the clipboard or in a drop ends at the end of its memory, when it has no NUL.
//! - Memory that the clipboard does not take is freed.
//! - A composition with fewer attributes than characters shows the rest as unknown.
//! - A structure for reconversion that says it is too small is refused.
//! - A window that could not be drawn to once (`WM_PAINT` inside `WM_PAINT`) leaves no
//!   region behind.
//! - Unregistering the classes allows to register them again completely. The original
//!   registers the class of the call tip only once in a process.
//! - `WM_GETTEXT` that fails because it would end within a surrogate pair gives empty
//!   text, not text without a NUL.
//! - Text at a null address is empty, and a missing status address is not written to.
//! - The window of candidates of an input method is placed for the height of a line after a
//!   pending change of the styles. The original leaves to the compiler whether it takes
//!   the height before or after that.
//! - `SetCoalescableTimer` is not looked up, as every Windows this port runs on has it.

mod clipboard;
mod dispatch;
mod drag_drop;
mod encoding;
mod folding;
mod host;
mod input_method;
mod keyboard;
mod mouse;
mod painting;
mod registration;
mod scroll;
pub mod seam;
pub mod system;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
pub(super) mod tests;
mod timers;

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use windows_sys::core::w;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{DeleteObject, HBITMAP, HMONITOR, HRGN};

#[allow(unused_imports, reason = "the API of the window; the product uses part of it")]
pub use drag_drop::{canonical_format, give_feedback, query_continue_drag, FormatEnumerator};
#[allow(unused_imports, reason = "the API of the window; the product uses part of it")]
pub use registration::{
    direct_function, direct_status_function, library_attached, library_detached, register_classes, release_resources, send_direct, CALL_TIP_CLASS_NAME, SCINTILLA_CLASS_NAME,
};

use mouse::ReverseArrowCursor;
use seam::{DragAndDrop, HanjaDictionary, PlatformServices, RenderTargets};
use timers::Timers;

use super::dpi::dpi_for_window;
use super::list_box::ListBoxX;
use super::window::{Menu, Win32Window};
use super::{MouseWheelDelta, SurfaceFactory};
use crate::sci::geometry::{ColourRGBA, PRectangle};
use crate::sci::indicator::Indicator;
use crate::sci::platform_window::PopUpMenu;
use crate::sci::scintilla_base::{ImeIndicator, ScintillaBase, ScintillaBaseHost, Windows};
use crate::sci::scintilla_types::IndicatorStyle;

/// `colourIME`.
const COLOUR_IME: ColourRGBA = ColourRGBA::rgb(0x0, 0x0, 0xff);

/// The clipboard formats that tell of a shape of the text, which no standard has. They are
/// those of Developer Studio and Borland Delphi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClipboardFormats {
    column_select: u16,
    borland_ide_block_type: u16,
    /// Copies or cuts of a full line when no text is selected.
    line_select: u16,
    vs_line_tag: u16,
}

/// `ScintillaWin`.
pub struct ScintillaWin {
    me: Weak<ScintillaWin>,
    pub base: Rc<ScintillaBase>,
    menu: Rc<Menu>,

    last_key_down_consumed: Cell<bool>,
    last_high_surrogate_char: Cell<u16>,

    captured_mouse: Cell<bool>,
    tracked_mouse_leave: Cell<bool>,
    typing_without_cursor: Cell<bool>,
    cursor_is_hidden: Cell<bool>,

    /// Intellimouse support
    lines_per_scroll: Cell<u32>,
    chars_per_scroll: Cell<u32>,
    vertical_wheel_delta: Cell<MouseWheelDelta>,
    horizontal_wheel_delta: Cell<MouseWheelDelta>,

    dpi: Cell<u32>,
    reverse_arrow_cursor: ReverseArrowCursor,

    rectangle_client: Cell<PRectangle>,
    rgn_update: Cell<HRGN>,

    has_ok_text: Cell<bool>,
    formats: ClipboardFormats,
    /// `SUCCEEDED(hrOle)`.
    ole_initialised: Cell<bool>,

    device_scale_factor: Cell<f32>,
    current_monitor: Cell<HMONITOR>,
    surfaces: Rc<dyn SurfaceFactory>,
    targets: Box<dyn RenderTargets>,
    /// `RenderTargets::valid`: false when the target is to be made again before painting.
    targets_valid: Cell<bool>,
    hanja: Rc<dyn HanjaDictionary>,
    drag_and_drop: Rc<dyn DragAndDrop>,

    timers: Timers,
    style_idle_in_queue: Cell<bool>,

    // The system caret
    sys_caret_bitmap: Cell<HBITMAP>,
    sys_caret_width: Cell<i32>,
    sys_caret_height: Cell<i32>,
}

impl ScintillaWin {
    /// The editor for a window that is being created.
    fn new(hwnd: HWND, services: &Arc<dyn PlatformServices>) -> Rc<Self> {
        let surfaces = services.surfaces();
        let menu = Rc::new(Menu::default());
        let window = Rc::new_cyclic(|me: &Weak<Self>| {
            let windows = Windows {
                main: Rc::new(Win32Window::new(hwnd)),
                margin: Rc::new(Win32Window::default()),
                list_box: Rc::new(ListBoxX::new(Rc::clone(&surfaces))),
                call_tip: Rc::new(Win32Window::default()),
                popup: Rc::clone(&menu) as Rc<dyn PopUpMenu>,
            };
            Self {
                me: me.clone(),
                base: ScintillaBase::new(windows, me.clone() as Weak<dyn ScintillaBaseHost>),
                menu,
                last_key_down_consumed: Cell::new(false),
                last_high_surrogate_char: Cell::new(0),
                captured_mouse: Cell::new(false),
                tracked_mouse_leave: Cell::new(false),
                typing_without_cursor: Cell::new(false),
                cursor_is_hidden: Cell::new(false),
                lines_per_scroll: Cell::new(0),
                chars_per_scroll: Cell::new(0),
                vertical_wheel_delta: Cell::default(),
                horizontal_wheel_delta: Cell::default(),
                dpi: Cell::new(dpi_for_window(hwnd)),
                reverse_arrow_cursor: ReverseArrowCursor::default(),
                rectangle_client: Cell::default(),
                rgn_update: Cell::new(ptr::null_mut()),
                has_ok_text: Cell::new(false),
                formats: ClipboardFormats {
                    column_select: clipboard::register_clipboard_type(w!("MSDEVColumnSelect")),
                    borland_ide_block_type: clipboard::register_clipboard_type(w!("Borland IDE Block Type")),
                    line_select: clipboard::register_clipboard_type(w!("MSDEVLineSelect")),
                    vs_line_tag: clipboard::register_clipboard_type(w!("VisualStudioEditorOperationsLineCutCopyClipboardTag")),
                },
                ole_initialised: Cell::new(false),
                device_scale_factor: Cell::new(1.0),
                current_monitor: Cell::new(ptr::null_mut()),
                surfaces,
                targets: services.render_targets(),
                targets_valid: Cell::new(true),
                hanja: services.hanja_dictionary(),
                drag_and_drop: services.drag_and_drop(),
                timers: Timers::default(),
                style_idle_in_queue: Cell::new(false),
                sys_caret_bitmap: Cell::new(ptr::null_mut()),
                sys_caret_width: Cell::new(0),
                sys_caret_height: Cell::new(0),
            }
        });
        let base = &window.base;
        base.model_mut().caret.period = timers::caret_period();

        // Initialize COM.  If the app has already done this it will have
        // no effect.  If the app hasn't, we really shouldn't ask them to call
        // it just so this internal feature works.
        window.ole_initialised.set(window.drag_and_drop.initialise());

        for (indicator, style) in [
            (ImeIndicator::Unknown, IndicatorStyle::Hidden),
            (ImeIndicator::Input, IndicatorStyle::Dots),
            (ImeIndicator::Converted, IndicatorStyle::CompositionThick),
            (ImeIndicator::Target, IndicatorStyle::StraightBox),
        ] {
            base.vs_mut().indicators[indicator.0 as usize] = Indicator::with_style(style, COLOUR_IME);
        }
        window
    }

    /// `MainHWND`.
    pub fn main_hwnd(&self) -> HWND {
        self.base.w_main.get_id()
    }

    /// The override of `Finalise`: end everything that uses the window, which is being
    /// destroyed.
    fn finalise_layers(&self) {
        self.base.base_finalise();
        self.cancel_all_timers();
        self.base.set_idle(false);
        self.drop_render_target();
        self.drag_and_drop.revoke(self.main_hwnd());
        if self.ole_initialised.replace(false) {
            self.drag_and_drop.uninitialise();
        }
    }

    /// The address that `SCI_GETDIRECTPOINTER` gives.
    fn pointer(&self) -> *const c_void {
        // Not from the reference, as whoever gets it also counts references with it
        self.me.as_ptr().cast()
    }
}

impl Drop for ScintillaWin {
    fn drop(&mut self) {
        let bitmap = self.sys_caret_bitmap.get();
        if !bitmap.is_null() {
            unsafe { DeleteObject(bitmap) };
        }
    }
}
