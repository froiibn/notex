// Rust port of Scintilla's ScintillaBase.h and ScintillaBase.cxx: an enhanced subclass of
// Editor with calltips, autocomplete and context menu.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The editor with the completion list, the call tip, the context menu and the messages
//! for lexers. The original is split here by topic, one file each; this file holds the
//! state. `host` is the seam to what the original overrides in `ScintillaWin`.
//!
//! # Layers
//!
//! `ScintillaBase` is the subclass in the middle: `Editor` below, the platform above. It
//! owns its `Editor`, dereferences to it, and is its `EditorHost`. The platform layer owns
//! the `ScintillaBase` and implements `ScintillaBaseHost`, which has all functions of
//! `EditorHost` and the two that are pure in `ScintillaBase`.
//!
//! - A call of a virtual function, as `base.insert_character(..)`, starts at the top
//!   whatever layer makes it: `Editor` asks its host, which is this layer, which asks the
//!   host above it.
//! - What the platform layer does not override is this layer's version, and where this layer
//!   has none, the editor's. Both have the name `base_` and the function's name, so a
//!   platform override calls `base.base_insert_character(..)` where the original calls
//!   `ScintillaBase::InsertCharacter`, and gets the nearest one.
//! - Here `self.editor.base_insert_character(..)` is `Editor::InsertCharacter`.
//!
//! # Re-entrancy
//!
//! The rules of `editor` apply: methods take `&self`, and no borrow is alive across
//! anything that can reach the application. Besides the editor's host these are here:
//!
//! - the list box, which tells of a selection (`SCN_AUTOCSELECTIONCHANGE`) before `select`
//!   returns; `AutoComplete` has its state in cells for that reason;
//! - moving, showing and destroying the list, the call tip's window and the menu, which
//!   runs window procedures;
//! - styling, and so also asking where a position is in the window.
//!
//! An application may cancel or replace the list in any notification about it. What
//! happens then depends on where the original reads its fields again, so this code reads
//! them at the same places.

mod auto_completion;
mod call_tips;
mod dispatch;
mod host;
mod input;
mod lex_state;

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::ops::Deref;
use std::rc::{Rc, Weak};

pub use host::{DetachedBaseHost, ScintillaBaseHost};

use super::auto_complete::AutoComplete;
use super::call_tip::CallTip;
use super::editor::{Editor, EditorHost};
use super::platform_window::{IListBoxDelegate, ListBox, PopUpMenu, Window};
use super::scintilla_types::{sci_enum, MultiAutoComplete, PopUp};

// Enumeration of commands and child windows

/// The control identifier of the call tip.
pub const ID_CALL_TIP: i32 = 1;
/// The control identifier of the completion list.
pub const ID_AUTO_COMPLETE: i32 = 2;

pub const IDCMD_UNDO: i32 = 10;
pub const IDCMD_REDO: i32 = 11;
pub const IDCMD_CUT: i32 = 12;
pub const IDCMD_COPY: i32 = 13;
pub const IDCMD_PASTE: i32 = 14;
pub const IDCMD_DELETE: i32 = 15;
pub const IDCMD_SELECT_ALL: i32 = 16;

sci_enum!(
    /// Indicators for the text an input method is composing.
    ImeIndicator { Input = 32, Target = 33, Converted = 34, Unknown = 35 }
);

/// The windows of an editor with popups. None of them has to be created yet.
pub struct Windows {
    pub main: Rc<dyn Window>,
    /// May be separate when using a scroll view for `main`.
    pub margin: Rc<dyn Window>,
    /// `ListBox::Allocate`.
    pub list_box: Rc<dyn ListBox>,
    pub call_tip: Rc<dyn Window>,
    pub popup: Rc<dyn PopUpMenu>,
}

/// `ScintillaBase`. Fields are public where the platform layers use them.
pub struct ScintillaBase {
    me: Weak<ScintillaBase>,
    host: RefCell<Weak<dyn ScintillaBaseHost>>,
    editor: Rc<Editor>,

    pub display_popup_menu: Cell<PopUp>,
    pub popup: Rc<dyn PopUpMenu>,
    pub ac: AutoComplete,

    ct: RefCell<CallTip>,

    /// 0 is an autocomplete list
    list_type: Cell<i32>,
    /// Maximum width of list, in average character widths
    max_list_width: Cell<i32>,
    /// Mode for autocompleting when multiple selections are present
    multi_auto_c_mode: Cell<MultiAutoComplete>,
}

impl Deref for ScintillaBase {
    type Target = Editor;
    fn deref(&self) -> &Editor {
        &self.editor
    }
}

impl ScintillaBase {
    /// An editor over windows that may not be created yet, with a new document. The host
    /// normally owns the result, which therefore refers to it weakly.
    pub fn new(windows: Windows, host: Weak<dyn ScintillaBaseHost>) -> Rc<Self> {
        let Windows { main, margin, list_box, call_tip, popup } = windows;
        Rc::new_cyclic(|me: &Weak<Self>| Self {
            me: me.clone(),
            host: RefCell::new(host),
            editor: Editor::new(main, margin, me.clone() as Weak<dyn EditorHost>),
            display_popup_menu: Cell::new(PopUp::All),
            popup,
            ac: AutoComplete::new(list_box),
            ct: RefCell::new(CallTip::new(call_tip)),
            list_type: Cell::new(0),
            max_list_width: Cell::new(0),
            multi_auto_c_mode: Cell::new(MultiAutoComplete::Once),
        })
    }

    /// Use another host, for a layer that is made after this one.
    pub fn set_base_host(&self, host: Weak<dyn ScintillaBaseHost>) {
        self.host.replace(host);
    }

    fn base_host(&self) -> Rc<dyn ScintillaBaseHost> {
        self.host.borrow().upgrade().unwrap_or_else(|| Rc::new(DetachedBaseHost))
    }

    /// The call tip. As with the editor's state, nothing that can reach the application
    /// may be called while the result is alive.
    pub fn ct(&self) -> Ref<'_, CallTip> {
        self.ct.borrow()
    }

    pub fn ct_mut(&self) -> RefMut<'_, CallTip> {
        self.ct.borrow_mut()
    }

    pub fn list_type(&self) -> i32 {
        self.list_type.get()
    }

    /// The settings that no other layer uses, for the test against the original.
    #[cfg(test)]
    pub fn private_list_state(&self) -> [i32; 2] {
        [self.max_list_width.get(), self.multi_auto_c_mode.get().0]
    }

    pub fn base_finalise(&self) {
        self.editor.base_finalise();
        self.popup.destroy();
    }

    fn list_delegate(&self) -> Weak<dyn IListBoxDelegate> {
        self.me.clone()
    }

    fn is_unicode_mode(&self) -> bool {
        self.code_page() == super::document::CP_UTF8
    }

    fn code_page(&self) -> i32 {
        self.doc().dbcs_code_page
    }
}
