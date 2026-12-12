//! What `ScintillaWin` overrides of `ScintillaBase` and `Editor`. Most of it is only
//! passed on to the file of its topic.

use std::ffi::CString;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuA, GetDlgCtrlID, GetParent, SendMessageW, SetWindowLongPtrW, CHILDID_SELF, EVENT_OBJECT_LOCATIONCHANGE, GWLP_ID, MF_DISABLED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, OBJID_CARET, WM_COMMAND, WM_NOTIFY,
};

use super::mouse::make_l_param;
use super::{system, ScintillaWin};
use crate::sci::case_folder::CaseFolder;
use crate::sci::dbcs::is_dbcs_code_page;
use crate::sci::document::CP_UTF8;
use crate::sci::editor::{CaseMapping, EditorResult, Message, NotificationData, SelectionText, TickReason, WorkItems};
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::Cursor;
use crate::sci::scintilla_base::{ScintillaBase, ScintillaBaseHost};
use crate::sci::scintilla_types::{Element, Technology};
use crate::sci::surface::Surface;
use crate::sci::win32::colour_from_sys;
use crate::sci::{Line, Position};

// `FocusChange`: the notifications of WM_COMMAND, those of edit controls.
const FOCUS_CHANGE_CHANGE: i32 = 768;
const FOCUS_CHANGE_SET_FOCUS: i32 = 512;
const FOCUS_CHANGE_KILL_FOCUS: i32 = 256;

impl ScintillaWin {
    fn parent(&self) -> HWND {
        unsafe { GetParent(self.main_hwnd()) }
    }

    fn send_command(&self, code: i32) {
        let w_param = make_l_param(self.base.get_ctrl_id(), code) as usize;
        unsafe { SendMessageW(self.parent(), WM_COMMAND, w_param, self.main_hwnd().expose_provenance() as isize) };
    }
}

impl ScintillaBaseHost for ScintillaWin {
    fn finalise(&self, _base: &ScintillaBase) {
        self.finalise_layers();
    }

    unsafe fn wnd_proc(&self, _base: &ScintillaBase, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
        // SAFETY: passed on.
        Ok(unsafe { ScintillaWin::wnd_proc(self, message, w_param, l_param) })
    }

    fn def_wnd_proc(&self, _base: &ScintillaBase, message: Message, w_param: usize, l_param: isize) -> isize {
        self.def_window_proc(message.0 as u32, w_param, l_param)
    }

    // Painting and the window

    fn allocate_surface(&self, _base: &ScintillaBase, technology: Technology) -> Option<Box<dyn Surface>> {
        Some(self.surfaces.allocate(technology))
    }

    fn get_client_rectangle(&self, _base: &ScintillaBase) -> PRectangle {
        self.rectangle_client.get()
    }

    fn paint_contains(&self, _base: &ScintillaBase, rc: PRectangle) -> bool {
        self.is_being_painted(rc)
    }

    /// `UpdateBaseElements`: the list is in the colours of the system.
    fn update_base_elements(&self, base: &ScintillaBase) {
        let mut changed = false;
        for (element, index) in [
            (Element::List, COLOR_WINDOWTEXT),
            (Element::ListBack, COLOR_WINDOW),
            (Element::ListSelected, COLOR_HIGHLIGHTTEXT),
            (Element::ListSelectedBack, COLOR_HIGHLIGHT),
        ] {
            changed |= base.vs_mut().set_element_base(element, colour_from_sys(index));
        }
        if changed {
            base.redraw();
        }
    }

    // Scrolling and the caret

    fn scroll_text(&self, base: &ScintillaBase, _lines_to_move: Line) {
        base.redraw();
        base.update_system_caret();
    }

    fn set_vertical_scroll_pos(&self, _base: &ScintillaBase) {
        self.show_vertical_position();
    }

    fn set_horizontal_scroll_pos(&self, _base: &ScintillaBase) {
        self.show_horizontal_position();
    }

    fn modify_scroll_bars(&self, _base: &ScintillaBase, n_max: Line, n_page: Line) -> bool {
        self.show_scroll_ranges(n_max, n_page)
    }

    fn notify_caret_move(&self, _base: &ScintillaBase) {
        unsafe { system::notify_win_event(EVENT_OBJECT_LOCATIONCHANGE, self.main_hwnd(), OBJID_CARET, CHILDID_SELF as i32) };
    }

    fn update_system_caret(&self, _base: &ScintillaBase) {
        self.move_system_caret();
    }

    // Notifications

    fn notify_change(&self, _base: &ScintillaBase) {
        self.send_command(FOCUS_CHANGE_CHANGE);
    }

    fn notify_focus(&self, base: &ScintillaBase, focus: bool) {
        if base.command_events.get() {
            self.send_command(if focus { FOCUS_CHANGE_SET_FOCUS } else { FOCUS_CHANGE_KILL_FOCUS });
        }
        base.base_notify_focus(focus);
    }

    fn notify_parent(&self, base: &ScintillaBase, mut scn: NotificationData) {
        scn.nmhdr.hwnd_from = self.main_hwnd();
        scn.nmhdr.id_from = base.get_ctrl_id() as usize;
        unsafe { SendMessageW(self.parent(), WM_NOTIFY, scn.nmhdr.id_from, (&raw const scn).expose_provenance() as isize) };
    }

    fn notify_double_click(&self, _base: &ScintillaBase, pt: Point, modifiers: i32) {
        self.tell_double_click(pt, modifiers);
    }

    fn set_ctrl_id(&self, _base: &ScintillaBase, identifier: i32) {
        unsafe { SetWindowLongPtrW(self.main_hwnd(), GWLP_ID, identifier as isize) };
    }

    fn get_ctrl_id(&self, _base: &ScintillaBase) -> i32 {
        unsafe { GetDlgCtrlID(self.main_hwnd()) }
    }

    // The clipboard and dragging

    fn copy(&self, _base: &ScintillaBase) {
        self.copy_selection();
    }

    fn can_paste(&self, _base: &ScintillaBase) -> bool {
        self.can_paste_text()
    }

    fn paste(&self, _base: &ScintillaBase) -> EditorResult {
        self.paste_text()
    }

    fn copy_to_clipboard(&self, _base: &ScintillaBase, selected_text: &SelectionText) {
        self.put_on_clipboard(selected_text);
    }

    fn claim_selection(&self, _base: &ScintillaBase) {
        // Windows does not have a primary selection
    }

    fn drag_threshold(&self, _base: &ScintillaBase, pt_start: Point, pt_now: Point) -> bool {
        self.past_drag_threshold(pt_start, pt_now)
    }

    fn start_drag(&self, _base: &ScintillaBase) {
        self.drag_selection();
    }

    // The mouse

    fn set_mouse_capture(&self, _base: &ScintillaBase, on: bool) {
        self.capture_mouse(on);
    }

    fn have_mouse_capture(&self, _base: &ScintillaBase) -> bool {
        // Cannot just see if GetCapture is this window as the scroll bar also sets capture for the window
        self.captured_mouse.get()
    }

    fn display_cursor(&self, _base: &ScintillaBase, cursor: Cursor) {
        self.show_cursor(cursor);
    }

    // Encodings

    fn valid_code_page(&self, _base: &ScintillaBase, code_page: i32) -> bool {
        code_page == 0 || code_page == CP_UTF8 || is_dbcs_code_page(code_page)
    }

    fn utf8_from_encoded(&self, _base: &ScintillaBase, encoded: &[u8]) -> Vec<u8> {
        self.utf8_from_document(encoded)
    }

    fn encoded_from_utf8(&self, _base: &ScintillaBase, utf8: &[u8]) -> Vec<u8> {
        self.document_from_utf8(utf8)
    }

    fn case_map_string(&self, _base: &ScintillaBase, s: &[u8], case_mapping: CaseMapping) -> Vec<u8> {
        self.map_case(s, case_mapping)
    }

    fn case_folder_for_encoding(&self, _base: &ScintillaBase) -> Box<dyn CaseFolder> {
        self.case_folder()
    }

    // Timers and idle time

    fn fine_ticker_running(&self, _base: &ScintillaBase, reason: TickReason) -> bool {
        self.timer_running(reason)
    }

    fn fine_ticker_start(&self, _base: &ScintillaBase, reason: TickReason, millis: i32, tolerance: i32) {
        self.start_timer(reason, millis, tolerance);
    }

    fn fine_ticker_cancel(&self, _base: &ScintillaBase, reason: TickReason) {
        self.cancel_timer(reason);
    }

    fn set_idle(&self, _base: &ScintillaBase, on: bool) -> bool {
        self.set_idle_timer(on)
    }

    fn idle_work(&self, _base: &ScintillaBase) {
        self.work_when_idle();
    }

    fn queue_idle_work(&self, _base: &ScintillaBase, items: WorkItems, up_to: Position) {
        self.queue_work(items, up_to);
    }

    // Popups

    fn create_call_tip_window(&self, _base: &ScintillaBase, _rc: PRectangle) {
        self.create_call_tip();
    }

    fn add_to_pop_up(&self, _base: &ScintillaBase, label: &str, cmd: i32, enabled: bool) {
        let menu = self.menu.get_id();
        let label = CString::new(label).unwrap_or_default();
        unsafe {
            if label.is_empty() {
                AppendMenuA(menu, MF_SEPARATOR, 0, c"".as_ptr().cast());
            } else {
                let flags = if enabled { MF_STRING } else { MF_STRING | MF_DISABLED | MF_GRAYED };
                AppendMenuA(menu, flags, cmd as usize, label.as_ptr().cast());
            }
        }
    }
}
