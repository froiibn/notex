//! Target replacement and capture-tag copying with reentrant range snapshots.
use crate::scintilla_editor_navigation::{Position, Range};
use crate::scintilla_editor_search::{Callback, Frame};
use std::ffi::c_void;
struct Editor {
    context: *mut c_void,
    callback: Callback,
    frame: Frame,
}
impl Editor {
    fn q(&mut self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut self.frame, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn replace(&mut self, kind: i32) -> Result<isize, ()> {
        self.q(0, 0, 0)?;
        self.q(1, 0, 0)?;
        if kind == 1 {
            self.q(10, 0, 0)?;
            if self.frame.text.is_null() {
                return Ok(0);
            }
            self.q(11, 0, 0)?;
        }
        if kind == 2 {
            self.q(2, 0, 0)?;
            self.q(12, 0, 0)?;
            let trimmed = self.frame.range;
            self.q(2, 0, 0)?;
            let start = if trimmed.caret.position == self.frame.range.caret.position {
                self.frame.range.caret
            } else {
                Position {
                    position: trimmed.caret.position,
                    virtual_space: 0,
                }
            };
            let end = Position {
                position: trimmed.anchor.position,
                virtual_space: 0,
            };
            self.frame.range = Range {
                caret: start.min(end),
                anchor: start.max(end),
            };
            self.q(3, 0, 0)?;
        }
        self.q(2, 0, 0)?;
        let mut range = self.frame.range;
        let length = range.anchor.position - range.caret.position;
        if length > 0 {
            self.q(4, range.caret.position, length)?;
        }
        self.frame.range = range;
        self.q(5, 0, 0)?;
        range.caret = self.frame.range.caret;
        range.anchor = range.caret;
        let inserted = self.q(6, range.caret.position, 0)?;
        range.anchor = Position {
            position: range.caret.position + inserted,
            virtual_space: 0,
        };
        self.frame.range = range;
        self.q(3, 0, 0)?;
        self.q(7, 0, 0)
    }
    fn tag(&mut self, number: i32, output: *mut u8) -> Result<isize, ()> {
        if (1..=9).contains(&number) {
            let name = [b'\\', b'0' + number as u8, 0];
            self.frame.text = name.as_ptr();
            self.frame.length = 2;
            self.q(20, 0, 0)?;
        }
        if !output.is_null() {
            if self.frame.text.is_null() {
                unsafe { *output = 0 };
            } else {
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        self.frame.text,
                        output,
                        self.frame.length.wrapping_add(1),
                    )
                };
            }
        }
        Ok(self.frame.length as isize)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_replace_target(
    context: *mut c_void,
    kind: i32,
    callback: Callback,
) -> isize {
    Editor {
        context,
        callback,
        frame: Frame::default(),
    }
    .replace(kind)
    .unwrap_or(0)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_capture_tag(
    context: *mut c_void,
    number: i32,
    output: *mut u8,
    callback: Callback,
) -> isize {
    Editor {
        context,
        callback,
        frame: Frame::default(),
    }
    .tag(number, output)
    .unwrap_or(0)
}
