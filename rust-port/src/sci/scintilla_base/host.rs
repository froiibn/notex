// The seam between the port of Scintilla's ScintillaBase.cxx and the platform layer that
// the original derives from it.

//! The virtual functions of `ScintillaBase`: `ScintillaBaseHost` is what `ScintillaWin`
//! overrides. It has the functions of `EditorHost` with the same names, defaults, and
//! rules about what may be called when (see `editor::host`), but they get the
//! `ScintillaBase`, and their defaults are its versions where it has one.
//!
//! An override that extends the original's function calls the one below it:
//!
//! ```ignore
//! fn notify_focus(&self, base: &ScintillaBase, focus: bool) {
//!     self.tell_parent_about_focus(focus);
//!     base.base_notify_focus(focus);
//! }
//! unsafe fn wnd_proc(&self, base: &ScintillaBase, message: Message, w: usize, l: isize) -> EditorResult<isize> {
//!     match message {
//!         Message::GetDirectPointer => Ok(self.pointer()),
//!         _ => unsafe { base.base_wnd_proc(message, w, l) },
//!     }
//! }
//! ```
//!
//! Do not import `EditorHost` where a `ScintillaBase` is used: its functions have the names
//! of the editor's and would be found first, as `ScintillaBase` is an `EditorHost`.
//!
//! Whoever calls a `ScintillaBase` keeps an `Rc` of it until the call returns, as a window
//! may be destroyed by what the application does meanwhile.
//!
//! Functions that only `ScintillaWin` has, such as painting or `WM_*` messages, are not
//! here, as nothing below it calls them. The windows and the menu are given to
//! `ScintillaBase::new`, where the original makes them as members.

use super::ScintillaBase;
use crate::sci::case_folder::CaseFolder;
use crate::sci::document::DocumentRef;
use crate::sci::editor::{with_editor_functions, CaseMapping, Editor, EditorHost, EditorResult, Message, NotificationData, SelectionText, TickReason, WorkItems};
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::Cursor;
use crate::sci::scintilla_types::{CharacterSource, Supports, Technology};
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::{Line, Position};

macro_rules! scintilla_base_host {
    (
        required { $($(#[$required_meta:meta])* fn $required:ident($($required_arg:ident: $required_type:ty),*) $(-> $required_result:ty)?;)* }
        provided { $($(#[$provided_meta:meta])* fn $provided:ident($($arg:ident: $type:ty),*) $(-> $result:ty)? = $base:ident;)* }
    ) => {
        /// The virtual functions of `ScintillaBase`.
        pub trait ScintillaBaseHost {
            $($(#[$required_meta])* fn $required(&self, base: &ScintillaBase, $($required_arg: $required_type),*) $(-> $required_result)?;)*
            $($(#[$provided_meta])* fn $provided(&self, base: &ScintillaBase, $($arg: $type),*) $(-> $result)? { base.$base($($arg),*) })*

            /// Creates the call tip's window, unless there is one already. It is
            /// `base.ct().w_call_tip`; the caller places and shows it.
            fn create_call_tip_window(&self, base: &ScintillaBase, rc: PRectangle);

            /// Adds an item to the context menu `base.popup`; a separator without a label.
            fn add_to_pop_up(&self, base: &ScintillaBase, label: &str, cmd: i32, enabled: bool);

            /// `WndProc`: the messages of this layer, then those of the layers below it, the
            /// first of which is `ScintillaBase::base_wnd_proc`.
            ///
            /// # Safety
            /// As for `Editor::wnd_proc`.
            unsafe fn wnd_proc(&self, base: &ScintillaBase, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
                // SAFETY: passed on.
                unsafe { base.base_wnd_proc(message, w_param, l_param) }
            }
        }

        /// The editor's calls go to the layer above, so that it has the first say.
        impl EditorHost for ScintillaBase {
            $(fn $required(&self, _editor: &Editor, $($required_arg: $required_type),*) $(-> $required_result)? { self.base_host().$required(self, $($required_arg),*) })*
            $(fn $provided(&self, _editor: &Editor, $($arg: $type),*) $(-> $result)? { self.base_host().$provided(self, $($arg),*) })*

            unsafe fn wnd_proc(&self, _editor: &Editor, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
                // SAFETY: passed on.
                unsafe { self.base_host().wnd_proc(self, message, w_param, l_param) }
            }
        }
    };
}

with_editor_functions!(scintilla_base_host);

impl ScintillaBase {
    pub fn create_call_tip_window(&self, rc: PRectangle) {
        self.base_host().create_call_tip_window(self, rc);
    }

    pub fn add_to_pop_up(&self, label: &str, cmd: i32, enabled: bool) {
        self.base_host().add_to_pop_up(self, label, cmd, enabled);
    }
}

/// The host when the platform layer is gone: it does nothing and has no surfaces.
pub struct DetachedBaseHost;

impl ScintillaBaseHost for DetachedBaseHost {
    fn set_horizontal_scroll_pos(&self, _base: &ScintillaBase) {}
    fn modify_scroll_bars(&self, _base: &ScintillaBase, _n_max: Line, _n_page: Line) -> bool {
        false
    }
    fn copy(&self, _base: &ScintillaBase) {}
    fn paste(&self, _base: &ScintillaBase) -> EditorResult {
        Ok(())
    }
    fn claim_selection(&self, _base: &ScintillaBase) {}
    fn notify_change(&self, _base: &ScintillaBase) {}
    fn notify_parent(&self, _base: &ScintillaBase, _scn: NotificationData) {}
    fn copy_to_clipboard(&self, _base: &ScintillaBase, _selected_text: &SelectionText) {}
    fn set_mouse_capture(&self, _base: &ScintillaBase, _on: bool) {}
    fn have_mouse_capture(&self, _base: &ScintillaBase) -> bool {
        false
    }
    fn utf8_from_encoded(&self, _base: &ScintillaBase, encoded: &[u8]) -> Vec<u8> {
        encoded.to_vec()
    }
    fn encoded_from_utf8(&self, _base: &ScintillaBase, utf8: &[u8]) -> Vec<u8> {
        utf8.to_vec()
    }
    fn allocate_surface(&self, _base: &ScintillaBase, _technology: Technology) -> Option<Box<dyn Surface>> {
        None
    }
    fn def_wnd_proc(&self, _base: &ScintillaBase, _message: Message, _w_param: usize, _l_param: isize) -> isize {
        0
    }
    fn create_call_tip_window(&self, _base: &ScintillaBase, _rc: PRectangle) {}
    fn add_to_pop_up(&self, _base: &ScintillaBase, _label: &str, _cmd: i32, _enabled: bool) {}
}
