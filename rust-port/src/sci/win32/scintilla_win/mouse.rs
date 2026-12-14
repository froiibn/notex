//! The mouse: its messages, the wheel, capture, the cursor and the context menu.

use std::cell::Cell;
use std::ptr;

use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, PtInRect, ScreenToClient};
use windows_sys::Win32::UI::Controls::{HOVER_DEFAULT, WM_MOUSELEAVE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, VK_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyCursor, GetWindowRect, LoadCursorW, SendMessageW, HCURSOR, IDC_ARROW, SM_CXDRAG, SM_CYDRAG, SPI_GETMOUSEVANISH, SPI_GETWHEELSCROLLCHARS,
    SPI_GETWHEELSCROLLLINES, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN,
};

use super::input_method::ImContext;
use super::{system, ScintillaWin};
use crate::scintilla_windows_cursor::notex_windows_mouse_modifiers;
use crate::sci::editor::{DragDrop, EditorResult, Message};
use crate::sci::geometry::{lround, Point};
use crate::sci::key_map::key_mod;
use crate::sci::platform_window::Cursor;
use crate::sci::scintilla_types::{flag_set, CursorShape, Wrap};
use crate::sci::win32::cursor::{load_reverse_arrow_cursor, CursorHelper};
use crate::sci::win32::dpi::system_metrics_for_dpi;
use crate::sci::win32::screen::try_cursor_pos;
use crate::sci::win32::{point_from_win_point, win_point_from_point, SurfaceFactory};
use crate::sci::{Line, INVALID_POSITION};

const MK_SHIFT: usize = 4;
const MK_CONTROL: usize = 8;
/// `WHEEL_PAGESCROLL`: the user's setting for "one screen at a time".
const WHEEL_PAGESCROLL: u32 = u32::MAX;

/// `POINTFromLParam`.
pub(super) const fn win_point_from_l_param(l_param: isize) -> POINT {
    POINT { x: l_param as u16 as i16 as i32, y: (l_param >> 16) as u16 as i16 as i32 }
}

/// `PointFromLParam`.
pub(super) const fn point_from_l_param(l_param: isize) -> Point {
    point_from_win_point(win_point_from_l_param(l_param))
}

/// `KeyboardIsKeyDown`.
pub(super) fn keyboard_is_key_down(key: u16) -> bool {
    unsafe { system::get_key_state(key.into()) < 0 }
}

/// `MouseModifiers`.
fn mouse_modifiers(w_param: usize) -> i32 {
    notex_windows_mouse_modifiers(w_param, keyboard_is_key_down(VK_MENU))
}

fn message_time() -> u32 {
    unsafe { system::get_message_time() as u32 }
}

/// `ReverseArrowCursor`: the cursor over the margin, loaded when it is first shown.
#[derive(Default)]
pub(super) struct ReverseArrowCursor {
    cursor: Cell<HCURSOR>,
    valid: Cell<bool>,
}

impl ReverseArrowCursor {
    pub fn invalidate(&self) {
        self.valid.set(false);
    }

    fn load(&self, dpi: u32, surfaces: &dyn SurfaceFactory) -> HCURSOR {
        let cursor = self.cursor.get();
        if !cursor.is_null() {
            if self.valid.get() {
                return cursor;
            }
            unsafe { DestroyCursor(cursor) };
        }
        self.valid.set(true);
        let painter = |helper: &CursorHelper, fill_colour, stroke_colour| surfaces.paint_arrow(helper, fill_colour, stroke_colour);
        self.cursor.set(load_reverse_arrow_cursor(dpi, Some(&painter)));
        if self.cursor.get().is_null() { unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) } } else { self.cursor.get() }
    }
}

impl Drop for ReverseArrowCursor {
    fn drop(&mut self) {
        if !self.cursor.get().is_null() {
            unsafe { DestroyCursor(self.cursor.get()) };
        }
    }
}

impl ScintillaWin {
    /// `MouseMessage`. The original also has a case for WM_MBUTTONDOWN here, which never
    /// comes because `WndProc` does not pass that message on.
    pub(super) fn mouse_message(&self, message: u32, w_param: usize, l_param: isize) -> EditorResult<isize> {
        match message {
            WM_LBUTTONDOWN => {
                // For IME, set the composition string as the result string.
                if let Some(imc) = ImContext::new(self.main_hwnd()) {
                    imc.notify(true);
                }
                unsafe { SetFocus(self.main_hwnd()) };
                self.base.button_down_with_modifiers(point_from_l_param(l_param), message_time(), mouse_modifiers(w_param));
            }
            WM_LBUTTONUP => self.base.button_up_with_modifiers(point_from_l_param(l_param), message_time(), mouse_modifiers(w_param))?,
            WM_RBUTTONDOWN => {
                unsafe { SetFocus(self.main_hwnd()) };
                let pt = point_from_l_param(l_param);
                if !self.base.point_in_selection(pt) {
                    self.base.cancel_modes();
                    self.base.set_empty_selection(self.base.position_from_location(pt, false, false));
                }
                self.base.right_button_down_with_modifiers(pt, message_time(), mouse_modifiers(w_param));
            }
            WM_MOUSEMOVE => {
                self.cursor_is_hidden.set(false); // to be shown by button_move_with_modifiers
                let pt = point_from_l_param(l_param);

                // Windows might send WM_MOUSEMOVE even though the mouse has not been moved:
                // http://blogs.msdn.com/b/oldnewthing/archive/2003/10/01/55108.aspx
                if self.base.pt_mouse_last.get() != pt {
                    self.set_track_mouse_leave_event(true);
                    self.base.button_move_with_modifiers(pt, message_time(), mouse_modifiers(w_param));
                }
            }
            WM_MOUSELEAVE => {
                self.set_track_mouse_leave_event(false);
                self.base.mouse_leave();
                return Ok(self.def_window_proc(message, w_param, l_param));
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => return self.wheel_message(message, w_param, l_param),
            _ => {}
        }
        Ok(0)
    }

    fn wheel_message(&self, message: u32, w_param: usize, l_param: isize) -> EditorResult<isize> {
        if !self.base.mouse_wheel_captures.get() {
            // if the mouse wheel is not captured, test if the mouse
            // pointer is over the editor window and if not, don't
            // handle the message but pass it on.
            let mut rc = RECT::default();
            unsafe { GetWindowRect(self.main_hwnd(), &mut rc) };
            if unsafe { PtInRect(&rc, win_point_from_l_param(l_param)) } == 0 {
                return Ok(self.def_window_proc(message, w_param, l_param));
            }
        }
        // if autocomplete list active then send mousewheel message to it
        if self.base.ac.active() {
            unsafe { SendMessageW(self.base.ac.lb.get_id(), message, w_param, l_param) };
            return Ok(0);
        }

        // Treat Shift+WM_MOUSEWHEEL as horizontal scrolling, not data-zoom.
        let horizontal = message == WM_MOUSEHWHEEL;
        if horizontal || w_param & MK_SHIFT != 0 {
            let wraps = self.base.vs().wrap.state != Wrap::None;
            let chars_per_scroll = self.chars_per_scroll.get();
            if wraps || chars_per_scroll == 0 {
                return Ok(self.def_window_proc(message, w_param, l_param));
            }

            let wheel_delta = if horizontal { &self.horizontal_wheel_delta } else { &self.vertical_wheel_delta };
            let mut delta = wheel_delta.get();
            let complete = delta.accumulate(w_param);
            if complete {
                let mut chars_to_scroll = (chars_per_scroll as i32).wrapping_mul(delta.actions());
                wheel_delta.set(delta);
                if horizontal {
                    // horizontal scroll is in reverse direction
                    chars_to_scroll = chars_to_scroll.wrapping_neg();
                }
                let width_to_scroll = lround(f64::from(chars_to_scroll) * self.base.vs().ave_char_width);
                let x_offset = self.base.model().x_offset;
                self.horizontal_scroll_to_clamped(x_offset.wrapping_add(width_to_scroll));
            } else {
                wheel_delta.set(delta);
            }
            // return 1 for Logitech mouse, https://www.pretentiousname.com/setpoint_hwheel/index.html
            return Ok(isize::from(horizontal));
        }

        // Either SCROLL vertically or ZOOM. We handle the wheel steppings calculation
        let lines_per_scroll = self.lines_per_scroll.get();
        if lines_per_scroll == 0 {
            return Ok(0);
        }
        let mut delta = self.vertical_wheel_delta.get();
        let complete = delta.accumulate(w_param);
        let actions = if complete { delta.actions() } else { 0 };
        self.vertical_wheel_delta.set(delta);
        if complete {
            let mut lines_to_scroll = if lines_per_scroll == WHEEL_PAGESCROLL { self.base.lines_on_screen() - 1 } else { lines_per_scroll as Line };
            if lines_to_scroll == 0 {
                lines_to_scroll = 1;
            }
            lines_to_scroll *= actions as Line;

            if w_param & MK_CONTROL != 0 {
                // Zoom! We play with the font sizes in the styles.
                // Number of steps/line is ignored, we just care if sizing up or down
                self.base.key_command(if lines_to_scroll < 0 { Message::ZoomIn } else { Message::ZoomOut })?;
            } else {
                // Scroll
                self.base.scroll_to(self.base.top_line.get() + lines_to_scroll, true);
            }
        }
        Ok(0)
    }

    /// `GetMouseParameters`.
    pub(super) fn get_mouse_parameters(&self) {
        // mouse pointer size and colour may changed
        self.reverse_arrow_cursor.invalidate();
        // This retrieves the number of lines per scroll as configured in the Mouse Properties sheet in Control Panel
        let mut lines = self.lines_per_scroll.get();
        unsafe { system::system_parameters_info(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
        self.lines_per_scroll.set(lines);
        let mut chars = self.chars_per_scroll.get();
        if unsafe { system::system_parameters_info(SPI_GETWHEELSCROLLCHARS, 0, (&raw mut chars).cast(), 0) } == 0 {
            // no horizontal scrolling configuration on Windows XP
            chars = if lines == WHEEL_PAGESCROLL { 3 } else { lines };
        }
        self.chars_per_scroll.set(chars);
        let mut vanish = i32::from(self.typing_without_cursor.get());
        unsafe { system::system_parameters_info(SPI_GETMOUSEVANISH, 0, (&raw mut vanish).cast(), 0) };
        self.typing_without_cursor.set(vanish != 0);
    }

    /// The override of `SetMouseCapture`.
    pub(super) fn capture_mouse(&self, on: bool) {
        if self.base.mouse_down_captures.get() {
            if on {
                unsafe { SetCapture(self.main_hwnd()) };
            } else {
                unsafe { ReleaseCapture() };
            }
        }
        self.captured_mouse.set(on);
    }

    /// `SetTrackMouseLeaveEvent`.
    fn set_track_mouse_leave_event(&self, on: bool) {
        if on && !self.tracked_mouse_leave.get() {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.main_hwnd(),
                dwHoverTime: HOVER_DEFAULT, // Unused but triggers Dr. Memory if not initialized
            };
            unsafe { system::track_mouse_event(&mut track) };
        }
        self.tracked_mouse_leave.set(on);
    }

    /// `HideCursorIfPreferred`.
    pub(super) fn hide_cursor_if_preferred(&self) {
        // SPI_GETMOUSEVANISH from OS.
        if self.typing_without_cursor.get() && !self.cursor_is_hidden.get() {
            unsafe { system::set_cursor(ptr::null_mut()) };
            self.cursor_is_hidden.set(true);
        }
    }

    /// The override of `DisplayCursor`.
    pub(super) fn show_cursor(&self, mut cursor: Cursor) {
        let cursor_mode = self.base.cursor_mode.get();
        if cursor_mode != CursorShape::Normal {
            cursor = Cursor::from_shape(cursor_mode);
        }
        if cursor == Cursor::ReverseArrow {
            let dpi = (self.dpi.get() as f32 * self.device_scale_factor.get()) as u32;
            unsafe { system::set_cursor(self.reverse_arrow_cursor.load(dpi, &*self.surfaces)) };
        } else {
            self.base.w_main.set_cursor(cursor);
        }
    }

    /// WM_SETCURSOR inside the client area.
    pub(super) fn set_cursor_message(&self) {
        if !self.cursor_is_hidden.get()
            && let Some(mut pt) = try_cursor_pos()
        {
            unsafe { ScreenToClient(self.main_hwnd(), &mut pt) };
            self.base.display_cursor(self.context_cursor(point_from_win_point(pt)));
        }
    }

    /// `ContextCursor`.
    fn context_cursor(&self, pt: Point) -> Cursor {
        let base = &self.base;
        if base.in_drag_drop.get() == DragDrop::Dragging {
            return Cursor::Up;
        }
        // Display regular (drag) cursor over selection
        if base.point_in_sel_margin(pt) {
            base.get_margin_cursor(pt)
        } else if base.drag_drop_enabled.get() && !base.selection_empty() && base.point_in_selection(pt) {
            Cursor::Arrow
        } else if base.point_is_hotspot(pt)
            || (self.hover_indicator_pos() != INVALID_POSITION && base.position_from_location(pt, true, true) != INVALID_POSITION)
        {
            Cursor::Hand
        } else {
            Cursor::Text
        }
    }

    fn hover_indicator_pos(&self) -> isize {
        self.base.model().hover_indicator_pos
    }

    /// `ShowContextMenu`: WM_CONTEXTMENU.
    pub(super) fn show_context_menu(&self, message: u32, w_param: usize, l_param: isize) -> EditorResult<isize> {
        let mut pt_screen = point_from_l_param(l_param);
        let pt_client;
        let mut point = win_point_from_l_param(l_param);
        if point.x == -1 && point.y == -1 {
            // Caused by keyboard so display menu near caret
            pt_client = self.base.point_main_caret();
            point = win_point_from_point(pt_client);
            unsafe { ClientToScreen(self.main_hwnd(), &mut point) };
            pt_screen = point_from_win_point(point);
        } else {
            unsafe { ScreenToClient(self.main_hwnd(), &mut point) };
            pt_client = point_from_win_point(point);
        }
        if self.base.should_display_popup(pt_client) {
            self.base.context_menu(pt_screen)?;
            return Ok(0);
        }
        Ok(self.def_window_proc(message, w_param, l_param))
    }

    /// The override of `DragThreshold`.
    pub(super) fn past_drag_threshold(&self, pt_start: Point, pt_now: Point) -> bool {
        let dpi = self.dpi.get();
        let x_move = (pt_start.x - pt_now.x).abs().trunc();
        let y_move = (pt_start.y - pt_now.y).abs().trunc();
        x_move > f64::from(system_metrics_for_dpi(SM_CXDRAG, dpi)) || y_move > f64::from(system_metrics_for_dpi(SM_CYDRAG, dpi))
    }

    /// The override of `NotifyDoubleClick`.
    pub(super) fn tell_double_click(&self, pt: Point, modifiers: i32) {
        self.base.base_notify_double_click(pt, modifiers);
        // Send myself a WM_LBUTTONDBLCLK, so the container can handle it too.
        let point = win_point_from_point(pt);
        let shift = if flag_set(modifiers, key_mod::SHIFT) { MK_SHIFT } else { 0 };
        unsafe { SendMessageW(self.main_hwnd(), WM_LBUTTONDBLCLK, shift, make_l_param(point.x, point.y)) };
    }
}

/// `MAKELPARAM`, `MAKEWPARAM` and `MAKELRESULT`.
pub(super) const fn make_l_param(low: i32, high: i32) -> isize {
    ((low as u16 as u32) | ((high as u16 as u32) << 16)) as isize
}
