//! Duplicate selections, add matching selections and dispatch clipboard shapes.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
#[repr(C)]
pub struct Frame {
    pub range: Range,
    pub text: *const u8,
    pub length: usize,
    pub eol: *const u8,
    pub eol_length: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            range: Range::default(),
            text: std::ptr::null(),
            length: 0,
            eol: std::ptr::null(),
            eol_length: 0,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
pub type Insert = unsafe extern "C" fn(*mut c_void, isize, *const u8, usize, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
    insert: Insert,
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, f: &mut Frame) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, f, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Frame::default())
    }
    fn frame(&self, op: u32, a: isize) -> Result<Frame, ()> {
        let mut f = Frame::default();
        self.call(op, a, 0, &mut f)?;
        Ok(f)
    }
    fn insert(&self, position: isize, text: *const u8, length: usize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.insert)(self.context, position, text, length, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn duplicate(&self, mut line: bool) -> Result<(), ()> {
        if self.q(0, 0, 0)? != 0 {
            line = true;
        }
        self.q(1, 0, 0)?;
        let eol = if line {
            self.q(2, 0, 0)?;
            self.frame(9, 0)?
        } else {
            Frame::default()
        };
        let mut index = 0;
        while index < self.q(3, 0, 0)? {
            let range = self.frame(4, index)?.range;
            let mut start = range.caret.min(range.anchor);
            let range = self.frame(4, index)?.range;
            let mut end = range.caret.max(range.anchor);
            if line {
                let at = self.frame(4, index)?.range.caret.position;
                let row = self.q(5, at, 0)?;
                start = Position {
                    position: self.q(6, row, 0)?,
                    virtual_space: 0,
                };
                end = Position {
                    position: self.q(7, row, 0)?,
                    virtual_space: 0,
                };
            }
            self.q(8, start.position, end.position)?;
            let text = self.frame(9, 0)?;
            let added = if line {
                self.insert(end.position, eol.eol, eol.eol_length)?
            } else {
                0
            };
            self.insert(end.position + added, text.text, text.length)?;
            self.q(10, 0, 0)?;
            index += 1;
        }
        if self.q(3, 0, 0)? != 0 && self.q(11, 0, 0)? != 0 {
            let mut f = self.frame(12, 0)?;
            if line {
                let row = self.q(5, f.range.caret.position, 0)?;
                // Preserve the original operand evaluation order in each
                // supported Windows compiler, including failure boundaries.
                let (next, current) = if cfg!(target_env = "msvc") {
                    let current = self.q(6, row, 0)?;
                    (self.q(6, row + 1, 0)?, current)
                } else {
                    let next = self.q(6, row + 1, 0)?;
                    (next, self.q(6, row, 0)?)
                };
                f.range.caret = Position {
                    position: f.range.caret.position + next - current,
                    virtual_space: 0,
                };
            }
            let rectangle = self.frame(14, 0)?.range;
            self.call(
                15,
                isize::from(rectangle.anchor > rectangle.caret),
                0,
                &mut f,
            )?;
            self.q(16, 0, 0)?;
        }
        Ok(())
    }
    fn add_matches(&self, one: bool) -> Result<(), ()> {
        if self.q(20, 0, 0)? != 0 || self.q(21, 0, 0)? == 0 {
            let start = self.q(23, self.q(22, 0, 0)?, -1)?;
            let end = self.q(23, start, 1)?;
            self.q(24, end, start)?;
        } else {
            if self.q(25, 0, 0)? == 0 {
                self.q(26, 0, 0)?;
            }
            let selection = self.frame(27, 0)?.range;
            let first = selection.caret.min(selection.anchor).position;
            let last = selection.caret.max(selection.anchor).position;
            self.q(8, first, last)?;
            let target = self.frame(28, 0)?.range;
            let a = target.caret.position;
            let b = target.anchor.position;
            let contains = |start: isize, end: isize, p: isize| {
                if start < end {
                    p >= start && p <= end
                } else {
                    p <= start && p >= end
                }
            };
            let overlap = contains(a, b, first)
                || contains(a, b, last)
                || contains(first, last, a)
                || contains(first, last, b);
            if overlap {
                if last < b {
                    self.q(29, last, b)?;
                }
                if a < first {
                    self.q(29, a, first)?;
                }
            } else {
                self.q(29, a, b)?;
            }
            let count = self.q(36, 0, 0)?;
            for index in 0..count {
                let range = self.frame(30, index)?.range;
                let mut start = range.caret.position;
                let end = range.anchor.position;
                loop {
                    let text = self.frame(9, 0)?;
                    let mut f = Frame::default();
                    f.range.anchor.position = text.length as isize;
                    let found = self.call(31, start, end, &mut f)?;
                    if found >= 0 {
                        let length = f.range.anchor.position;
                        self.q(32, found + length, found)?;
                        self.q(33, 0, 0)?;
                        self.q(34, 0, 0)?;
                        self.q(35, 0, 0)?;
                        if one {
                            return Ok(());
                        }
                        start = found + length;
                    } else {
                        break;
                    }
                }
            }
        }
        Ok(())
    }
    fn paste(&self, shape: isize) -> Result<(), ()> {
        if self.q(70, 0, 0)? != 0 {
            self.q(71, 0, 0)?;
        }
        let text = self.frame(72, 0)?;
        if shape == 1 {
            let mut f = self.frame(73, 0)?;
            self.call(74, 0, 0, &mut f)?;
        } else if shape == 2 {
            let position = self.q(75, 0, 0)?;
            let mut inserted = self.insert(position, text.text, text.length)?;
            if text.length != 0 {
                let last = unsafe { *text.text.add(text.length - 1) };
                if last != b'\r' && last != b'\n' {
                    self.q(2, 0, 0)?;
                    let eol = self.frame(9, 0)?;
                    inserted += self.insert(position + inserted, eol.eol, eol.eol_length)?;
                }
            }
            if self.q(22, 0, 0)? == position {
                self.q(76, self.q(22, 0, 0)? + inserted, 0)?;
            }
        } else {
            self.q(77, 0, 0)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_transfer(
    context: *mut c_void,
    kind: u32,
    argument: isize,
    callback: Callback,
    insert: Insert,
) {
    let e = Editor {
        context,
        callback,
        insert,
    };
    let _ = match kind {
        0 => e.duplicate(argument != 0),
        1 => e.add_matches(argument == 0),
        2 => e.paste(argument),
        _ => Ok(()),
    };
}
