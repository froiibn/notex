//! Per-caret and whole-line indentation, including rectangular restoration.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Range, *mut isize) -> bool;
pub type Insert = unsafe extern "C" fn(*mut c_void, isize, *const u8, usize, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
    insert: Insert,
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, range: &mut Range) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, range, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn get(&self, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(5, index, 0, &mut range)?;
        Ok(range)
    }
    fn set(&self, index: isize, mut range: Range) -> Result<(), ()> {
        self.call(15, index, 0, &mut range)?;
        Ok(())
    }
    fn single(&self, index: isize, position: isize) -> Result<(), ()> {
        let caret = Position {
            position,
            virtual_space: 0,
        };
        self.set(
            index,
            Range {
                caret,
                anchor: caret,
            },
        )
    }
    fn insert(&self, position: isize, text: &[u8]) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.insert)(self.context, position, text.as_ptr(), text.len(), &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn indent(&self, forwards: bool, line_indent: bool) -> Result<(), ()> {
        self.q(0, 0, 0)?;
        let original_type = self.q(1, 0, 0)?;
        if self.q(2, 0, 0)? != 0 {
            self.q(3, 1, 0)?;
        }
        let mut index = 0;
        while index < self.q(4, 0, 0)? {
            let anchor = self.get(index)?.anchor.position;
            let anchor_line = self.q(6, anchor, 0)?;
            let mut caret = self.get(index)?.caret.position;
            let current_line = self.q(6, caret, 0)?;
            if anchor_line == current_line && !line_indent {
                let step = self.q(7, 0, 0)?;
                if forwards {
                    let range = self.get(index)?;
                    let first = range.caret.min(range.anchor).position;
                    let range = self.get(index)?;
                    let count = (range.caret.position - range.anchor.position).abs();
                    self.q(8, first, count)?;
                    caret = self.get(index)?.caret.position;
                    let indentation = self.q(9, current_line, 0)?;
                    let column = self.q(10, caret, 0)?;
                    if column <= indentation && self.q(11, 0, 0)? != 0 {
                        let selected =
                            self.q(12, current_line, indentation + step - indentation % step)?;
                        self.single(index, selected)?;
                    } else if self.q(13, 0, 0)? != 0 {
                        let count = self.insert(caret, b"\t")?;
                        self.single(index, caret + count)?;
                    } else {
                        let tab = self.q(14, 0, 0)?;
                        let divisor = self.q(14, 0, 0)?;
                        let spaces = tab - column % divisor;
                        let text = vec![b' '; spaces as usize];
                        let count = self.insert(caret, &text)?;
                        self.single(index, caret + count)?;
                    }
                } else {
                    let indentation = self.q(9, current_line, 0)?;
                    let column = self.q(10, caret, 0)?;
                    if column <= indentation && self.q(11, 0, 0)? != 0 {
                        let selected = self.q(12, current_line, indentation - step)?;
                        self.single(index, selected)?;
                    } else {
                        let divisor = self.q(14, 0, 0)?;
                        let tab = self.q(14, 0, 0)?;
                        let new_column = (((column - 1) / divisor) * tab).max(0);
                        let mut position = caret;
                        while self.q(10, position, 0)? > new_column {
                            position -= 1;
                        }
                        self.single(index, position)?;
                    }
                }
            } else {
                let anchor = self.get(index)?.anchor.position;
                let anchor_offset = anchor - self.q(16, anchor_line, 0)?;
                let current_offset = caret - self.q(16, current_line, 0)?;
                let top = anchor_line.min(current_line);
                let mut bottom = anchor_line.max(current_line);
                let last_start = self.q(16, bottom, 0)?;
                let anchor = self.get(index)?.anchor.position;
                if last_start == anchor || self.q(16, bottom, 0)? == caret {
                    bottom -= 1;
                }
                let mut range = Range::default();
                range.anchor.position = top;
                self.call(17, isize::from(forwards), bottom, &mut range)?;
                let caret_line = if anchor_line < current_line && current_offset != 0 {
                    current_line + 1
                } else {
                    current_line
                };
                let anchor_line = if anchor_line >= current_line && anchor_offset != 0 {
                    anchor_line + 1
                } else {
                    anchor_line
                };
                self.call(20, caret_line, anchor_line, &mut range)?;
                self.set(index, range)?;
            }
            index += 1;
        }
        self.q(3, original_type, 0)?;
        self.q(18, 0, 0)?;
        self.q(19, 0, 0)?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_indent(
    context: *mut c_void,
    forwards: bool,
    line_indent: bool,
    callback: Callback,
    insert: Insert,
) {
    let editor = Editor {
        context,
        callback,
        insert,
    };
    let _ = editor.indent(forwards, line_indent);
}
