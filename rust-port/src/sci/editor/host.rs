// Rust port of the virtual functions of Scintilla's Editor.h.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! What a layer above the editor overrides. The editor calls `self.redraw()`, which asks
//! its host, whose `redraw` is by default `editor.base_redraw()`, the original's
//! `Editor::Redraw`. A layer overrides a function by writing it in its `EditorHost` and
//! calls the version below itself where the original writes `Editor::KeyCommand(...)`:
//!
//! ```ignore
//! impl EditorHost for ScintillaBase {
//!     fn key_command(&self, editor: &Editor, message: Message) -> EditorResult<i32> {
//!         if self.ac.active() { /* ... */ }
//!         editor.base_key_command(message)
//!     }
//!     fn set_mouse_capture(&self, editor: &Editor, on: bool) {
//!         self.platform.set_mouse_capture(editor, on) // pure virtual for this layer too
//!     }
//! }
//! ```
//!
//! With two layers the lower one is the editor's host and passes on what it does not
//! override to the upper one, which in turn calls the lower one's functions for its base
//! versions. `scintilla_base::host` is such a layer; it makes its own trait from the same
//! list of functions, `with_editor_functions`.
//!
//! **Queries** are called while the editor's state is borrowed, so they must not change
//! the editor or reach the application: `get_visible_origin_in_main`, `client_size`,
//! `get_client_rectangle`, `get_client_drawing_rectangle`, `lines_on_screen`,
//! `allocate_surface`, `create_measurement_surface`, `create_drawing_surface`,
//! `have_mouse_capture`, `valid_code_page`, the encoding conversions and `get_ctrl_id`.
//! `lines_on_screen` and `get_visible_origin_in_main` are also asked while the model is
//! borrowed for changing it. Everything else may send messages back.
//!
//! `Initialise` is missing: nothing in `Editor` or `ScintillaBase` calls it.

use super::{CaseMapping, Editor, EditorResult, Message, NotificationData, SelectionText, TickReason, WorkItems};
use crate::sci::case_folder::CaseFolder;
use crate::sci::document::DocumentRef;
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::Cursor;
use crate::sci::scintilla_types::{CharacterSource, Supports, Technology};
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::{Line, Position};

macro_rules! editor_host {
    (
        required { $($(#[$required_meta:meta])* fn $required:ident($($required_arg:ident: $required_type:ty),*) $(-> $required_result:ty)?;)* }
        provided { $($(#[$provided_meta:meta])* fn $provided:ident($($arg:ident: $type:ty),*) $(-> $result:ty)? = $base:ident;)* }
    ) => {
        /// The virtual functions of `Editor`: those that are pure in the original are
        /// required, the others default to the editor's own version.
        pub trait EditorHost {
            $($(#[$required_meta])* fn $required(&self, editor: &Editor, $($required_arg: $required_type),*) $(-> $required_result)?;)*
            $($(#[$provided_meta])* fn $provided(&self, editor: &Editor, $($arg: $type),*) $(-> $result)? { editor.$base($($arg),*) })*

            /// `WndProc`: the messages of this layer, then those of the layers below it,
            /// the last of which is `Editor::base_wnd_proc`.
            ///
            /// # Safety
            /// As for `Editor::wnd_proc`.
            unsafe fn wnd_proc(&self, editor: &Editor, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
                // SAFETY: passed on.
                unsafe { editor.base_wnd_proc(message, w_param, l_param) }
            }
        }

        /// Calls through the host.
        impl Editor {
            $($(#[$required_meta])* pub fn $required(&self, $($required_arg: $required_type),*) $(-> $required_result)? { self.host().$required(self, $($required_arg),*) })*
            $($(#[$provided_meta])* pub fn $provided(&self, $($arg: $type),*) $(-> $result)? { self.host().$provided(self, $($arg),*) })*
        }
    };
}

/// Passes the virtual functions of `Editor` to another macro.
macro_rules! with_editor_functions {
    ($then:ident) => {
        $then! {
            required {
                fn set_horizontal_scroll_pos();
                fn modify_scroll_bars(n_max: Line, n_page: Line) -> bool;
                fn copy();
                fn paste() -> EditorResult;
                fn claim_selection();
                /// `SCEN_CHANGE`.
                fn notify_change();
                /// The host fills in the header's window and identifier.
                fn notify_parent(scn: NotificationData);
                fn copy_to_clipboard(selected_text: &SelectionText);
                fn set_mouse_capture(on: bool);
                fn have_mouse_capture() -> bool;
                fn utf8_from_encoded(encoded: &[u8]) -> Vec<u8>;
                fn encoded_from_utf8(utf8: &[u8]) -> Vec<u8>;
                /// `Surface::Allocate`.
                fn allocate_surface(technology: Technology) -> Option<Box<dyn Surface>>;
                fn def_wnd_proc(message: Message, w_param: usize, l_param: isize) -> isize;
            }
            provided {
                fn finalise() = base_finalise;
                /// The top left visible point in main window coordinates. Will be 0,0 except for
                /// scroll views where it will be equivalent to the current scroll position.
                fn get_visible_origin_in_main() -> Point = base_get_visible_origin_in_main;
                fn client_size() -> Point = base_client_size;
                fn get_client_rectangle() -> PRectangle = base_get_client_rectangle;
                fn get_client_drawing_rectangle() -> PRectangle = base_get_client_drawing_rectangle;
                fn lines_on_screen() -> Line = base_lines_on_screen;
                fn abandon_paint() -> bool = base_abandon_paint;
                fn redraw_rect(rc: PRectangle) = base_redraw_rect;
                fn discard_overdraw() = base_discard_overdraw;
                fn redraw() = base_redraw;
                fn scroll_text(lines_to_move: Line) = base_scroll_text;
                fn notify_caret_move() = base_notify_caret_move;
                fn update_system_caret() = base_update_system_caret;
                fn set_vertical_scroll_pos() = base_set_vertical_scroll_pos;
                fn reconfigure_scroll_bars() = base_reconfigure_scroll_bars;
                fn set_scroll_bars() = base_set_scroll_bars;
                fn insert_character(sv: &[u8], char_source: CharacterSource) -> EditorResult = base_insert_character;
                fn cut() -> EditorResult = base_cut;
                fn can_paste() -> bool = base_can_paste;
                fn select_all() = base_select_all;
                fn undo() -> EditorResult = base_undo;
                fn redo() -> EditorResult = base_redo;
                fn notify_focus(focus: bool) = base_notify_focus;
                fn set_ctrl_id(identifier: i32) = base_set_ctrl_id;
                fn get_ctrl_id() -> i32 = base_get_ctrl_id;
                fn notify_style_to_needed(end_style_needed: Position) = base_notify_style_to_needed;
                fn notify_double_click(pt: Point, modifiers: i32) = base_notify_double_click;
                fn case_map_string(s: &[u8], case_mapping: CaseMapping) -> Vec<u8> = base_case_map_string;
                fn cancel_modes() = base_cancel_modes;
                fn key_command(message: Message) -> EditorResult<i32> = base_key_command;
                fn key_default(key: i32, modifiers: i32) -> i32 = base_key_default;
                fn case_folder_for_encoding() -> Box<dyn CaseFolder> = base_case_folder_for_encoding;
                fn display_cursor(cursor: Cursor) = base_display_cursor;
                fn drag_threshold(pt_start: Point, pt_now: Point) -> bool = base_drag_threshold;
                fn start_drag() = base_start_drag;
                fn button_down_with_modifiers(pt: Point, cur_time: u32, modifiers: i32) = base_button_down_with_modifiers;
                fn right_button_down_with_modifiers(pt: Point, cur_time: u32, modifiers: i32) = base_right_button_down_with_modifiers;
                fn tick_for(reason: TickReason) = base_tick_for;
                fn fine_ticker_running(reason: TickReason) -> bool = base_fine_ticker_running;
                fn fine_ticker_start(reason: TickReason, millis: i32, tolerance: i32) = base_fine_ticker_start;
                fn fine_ticker_cancel(reason: TickReason) = base_fine_ticker_cancel;
                /// Asks the platform for idle time, or for none. Whether it has any to give.
                fn set_idle(on: bool) -> bool = base_set_idle;
                fn update_base_elements() = base_update_base_elements;
                fn idle_work() = base_idle_work;
                fn queue_idle_work(items: WorkItems, up_to: Position) = base_queue_idle_work;
                fn supports_feature(feature: Supports) -> i32 = base_supports_feature;
                fn paint_contains(rc: PRectangle) -> bool = base_paint_contains;
                /// `None` for a new document.
                fn set_doc_pointer(document: Option<DocumentRef>) = base_set_doc_pointer;
                fn valid_code_page(code_page: i32) -> bool = base_valid_code_page;
                fn create_measurement_surface() -> Option<Box<dyn Surface>> = base_create_measurement_surface;
                /// With the editor's own technology when none is given.
                fn create_drawing_surface(sid: SurfaceId, technology: Option<Technology>) -> Option<Box<dyn Surface>> = base_create_drawing_surface;
            }
        }
    };
}
pub(in crate::sci) use with_editor_functions;

with_editor_functions!(editor_host);

/// The host of an editor whose owner is gone: it does nothing and has no surfaces.
pub struct DetachedHost;

impl EditorHost for DetachedHost {
    fn set_horizontal_scroll_pos(&self, _editor: &Editor) {}
    fn modify_scroll_bars(&self, _editor: &Editor, _n_max: Line, _n_page: Line) -> bool {
        false
    }
    fn copy(&self, _editor: &Editor) {}
    fn paste(&self, _editor: &Editor) -> EditorResult {
        Ok(())
    }
    fn claim_selection(&self, _editor: &Editor) {}
    fn notify_change(&self, _editor: &Editor) {}
    fn notify_parent(&self, _editor: &Editor, _scn: NotificationData) {}
    fn copy_to_clipboard(&self, _editor: &Editor, _selected_text: &SelectionText) {}
    fn set_mouse_capture(&self, _editor: &Editor, _on: bool) {}
    fn have_mouse_capture(&self, _editor: &Editor) -> bool {
        false
    }
    fn utf8_from_encoded(&self, _editor: &Editor, encoded: &[u8]) -> Vec<u8> {
        encoded.to_vec()
    }
    fn encoded_from_utf8(&self, _editor: &Editor, utf8: &[u8]) -> Vec<u8> {
        utf8.to_vec()
    }
    fn allocate_surface(&self, _editor: &Editor, _technology: Technology) -> Option<Box<dyn Surface>> {
        None
    }
    fn def_wnd_proc(&self, _editor: &Editor, _message: Message, _w_param: usize, _l_param: isize) -> isize {
        0
    }
}
