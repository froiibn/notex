// Rust port of the notification structures of Scintilla's ScintillaStructures.h
// (`SCNotification`).
// Copyright 2019 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::ffi::{c_char, c_void};
use std::ptr;

use super::Message;
use crate::sci::document::{modification, DocModification};
use crate::sci::scintilla_types::{CharacterSource, CompletionMethods, Notification, Update};
use crate::sci::{Line, Position};

/// Compatible with the Windows `NMHDR`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyHeader {
    pub hwnd_from: *mut c_void,
    pub id_from: usize,
    pub code: Notification,
}

/// What `notify_parent` tells the application. It is sent as it is, so the layout is the
/// original's. Fields a notification does not use are 0. `text` is only valid during the
/// call.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotificationData {
    pub nmhdr: NotifyHeader,
    pub position: Position,
    pub ch: i32,
    /// `key_mod` flags.
    pub modifiers: i32,
    /// `modification` flags.
    pub modification_type: i32,
    pub text: *const c_char,
    pub length: Position,
    pub lines_added: Position,
    pub message: Message,
    pub w_param: usize,
    pub l_param: isize,
    pub line: Line,
    pub fold_level_now: i32,
    pub fold_level_prev: i32,
    pub margin: i32,
    pub list_type: i32,
    pub x: i32,
    pub y: i32,
    pub token: i32,
    pub annotation_lines_added: Position,
    pub updated: Update,
    pub list_completion_method: CompletionMethods,
    pub character_source: CharacterSource,
}

impl NotificationData {
    pub const fn new(code: Notification) -> Self {
        Self {
            nmhdr: NotifyHeader { hwnd_from: ptr::null_mut(), id_from: 0, code },
            position: 0,
            ch: 0,
            modifiers: 0,
            modification_type: modification::NONE,
            text: ptr::null(),
            length: 0,
            lines_added: 0,
            message: Message(0),
            w_param: 0,
            l_param: 0,
            line: 0,
            fold_level_now: 0,
            fold_level_prev: 0,
            margin: 0,
            list_type: 0,
            x: 0,
            y: 0,
            token: 0,
            annotation_lines_added: 0,
            updated: Update::None,
            list_completion_method: CompletionMethods(0),
            character_source: CharacterSource::DirectInput,
        }
    }

    /// `SCN_MODIFIED` for a change. The text stays in `mh`.
    pub fn modified(mh: &DocModification) -> Self {
        Self {
            position: mh.position,
            modification_type: mh.modification_type,
            text: mh.text.as_ref().map_or(ptr::null(), |text| text.as_ptr().cast()),
            length: mh.length,
            lines_added: mh.lines_added,
            line: mh.line,
            fold_level_now: mh.fold_level_now,
            fold_level_prev: mh.fold_level_prev,
            token: mh.token as i32,
            annotation_lines_added: mh.annotation_lines_added,
            ..Self::new(Notification::Modified)
        }
    }
}
