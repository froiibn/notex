// Rust port of `WndProc` of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! Messages by topic, one file each. Which parameter of a message is an address, and of
//! what, is what ScintillaMessages.h and the documentation of `SCI_*` say.

mod appearance;
mod control;
mod lines;
mod selection;
mod text;

use super::params::Params;
use super::{Editor, EditorResult, Message};

/// What became of a message.
enum Reply {
    /// Complete, with this result.
    Value(isize),
    /// Complete with the result 0. If there was a change that needs its selection saved
    /// and it wasn't explicitly saved then that is still to do.
    Done,
    /// For another topic.
    Elsewhere,
}

impl Reply {
    fn flag(value: bool) -> Self {
        Self::Value(isize::from(value))
    }

    fn int(value: i32) -> Self {
        Self::Value(value as isize)
    }
}

type Topic = unsafe fn(&Editor, Message, Params) -> EditorResult<Reply>;

const TOPICS: [Topic; 5] = [Editor::text_message, Editor::selection_message, Editor::line_message, Editor::appearance_message, Editor::control_message];

impl Editor {
    /// Handles a message of an application (`WndProc`, through the virtual function).
    ///
    /// # Safety
    /// Parameters that are addresses for this message are null or valid for what it reads
    /// and writes there. Text it reads stays as it is until the message returns, also
    /// while it is notifying. Document pointers are those that `GetDocPointer`,
    /// `CreateDocument` or a loader gave, and their documents still exist.
    pub unsafe fn wnd_proc(&self, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
        // The application may destroy the editor's owner from a notification
        let _alive = self.me.upgrade();
        // SAFETY: the caller's promise.
        unsafe { self.host().wnd_proc(self, message, w_param, l_param) }
    }

    /// `Editor::WndProc`.
    ///
    /// # Safety
    /// As for `wnd_proc`.
    pub unsafe fn base_wnd_proc(&self, message: Message, w_param: usize, l_param: isize) -> EditorResult<isize> {
        // Optional macro recording hook
        if self.recording_macro.get() {
            self.notify_macro_record(message, w_param, l_param);
        }

        for topic in TOPICS {
            // SAFETY: the caller's promise.
            match unsafe { topic(self, message, Params { w: w_param, l: l_param }) }? {
                Reply::Value(value) => return Ok(value),
                Reply::Done => {
                    self.remember_current_selection_for_redo_onto_stack();
                    return Ok(0);
                }
                Reply::Elsewhere => {}
            }
        }
        Ok(self.def_wnd_proc(message, w_param, l_param))
    }
}
