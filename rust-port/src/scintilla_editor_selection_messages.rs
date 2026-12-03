//! Indexed selection setters and selection-mode transitions.
#![allow(non_upper_case_globals)]
use crate::scintilla_editor_navigation::{Callback, Position, Range};
use std::ffi::c_void;
#[allow(dead_code, non_upper_case_globals)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
unsafe extern "C" {
    fn notex_selection_range_set(range: &mut Range, position: &Position, start: bool);
}
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, r: &mut Range) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, r, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn get(&self, op: u32, index: usize) -> Result<Range, ()> {
        let mut r = Range::default();
        self.call(op, index as isize, 0, &mut r)?;
        Ok(r)
    }
    fn invalidate(&self, index: usize) -> Result<(), ()> {
        let range = self.get(1, index)?;
        self.q(
            3,
            range.caret.min(range.anchor).position,
            range.caret.max(range.anchor).position,
        )?;
        Ok(())
    }
    fn indexed(&self, message: i32, index: usize, value: isize) -> Result<(), ()> {
        use message::*;
        if index >= self.q(0, 0, 0)? as usize {
            return Ok(());
        }
        self.invalidate(index)?;
        if matches!(
            message,
            SetSelectionNCaret
                | SetSelectionNAnchor
                | SetSelectionNCaretVirtualSpace
                | SetSelectionNAnchorVirtualSpace
                | SetSelectionNStart
                | SetSelectionNEnd
        ) {
            let mut range = self.get(1, index)?;
            let position = Position {
                position: value,
                virtual_space: 0,
            };
            match message {
                SetSelectionNCaret => range.caret = position,
                SetSelectionNAnchor => range.anchor = position,
                SetSelectionNCaretVirtualSpace => {
                    if value >= 0 {
                        range.caret.virtual_space = value;
                    }
                }
                SetSelectionNAnchorVirtualSpace => {
                    if value >= 0 {
                        range.anchor.virtual_space = value;
                    }
                }
                SetSelectionNStart | SetSelectionNEnd => unsafe {
                    notex_selection_range_set(&mut range, &position, message == SetSelectionNStart)
                },
                _ => {}
            }
            self.call(2, index as isize, 0, &mut range)?;
        }
        self.invalidate(index)?;
        self.q(4, 0, 0)?;
        Ok(())
    }
    fn mode(&self, mode: usize, extend: bool) -> Result<(), ()> {
        let new = match mode as i32 {
            1 => 2,
            2 => 3,
            3 => 4,
            _ => 1,
        };
        if extend {
            let moving = self.q(10, 0, 0)? == 0 || self.q(11, 0, 0)? != new;
            self.q(12, isize::from(moving), 0)?;
        }
        self.q(13, new, 0)?;
        match new {
            2 => {
                let mut range = self.get(14, 0)?;
                self.call(15, 0, 0, &mut range)?;
            }
            3 => {
                let mut range = self.get(14, 0)?;
                self.call(16, 0, 0, &mut range)?;
            }
            _ => {}
        }
        self.q(17, 0, 0)?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_selection_messages(
    context: *mut c_void,
    kind: u32,
    message: i32,
    index: usize,
    value: isize,
    extend: bool,
    callback: Callback,
) {
    let e = Editor { context, callback };
    let _ = if kind == 0 {
        e.indexed(message, index, value)
    } else {
        e.mode(index, extend)
    };
}
