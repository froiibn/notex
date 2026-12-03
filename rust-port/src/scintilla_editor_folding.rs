//! Fold expansion/contraction controllers; document/contraction storage stays opaque.
use crate::scintilla_editor_navigation::{Callback, Range};
use std::ffi::c_void;
const MASK: i32 = 0xfff;
const HEADER: i32 = 0x2000;
const WHITE: i32 = 0x1000;
fn header(level: i32) -> bool {
    level & HEADER != 0
}
fn number(level: i32) -> i32 {
    level & MASK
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
    fn visible(&self, start: isize, end: isize, visible: bool) -> Result<(), ()> {
        let mut r = Range::default();
        r.caret.virtual_space = isize::from(visible);
        self.call(3, start, end, &mut r)?;
        Ok(())
    }
    fn set_expanded(&self, line: isize, expanded: bool) -> Result<(), ()> {
        if self.q(5, line, isize::from(expanded))? != 0 {
            self.q(10, 0, 0)?;
        }
        Ok(())
    }
    fn expand(&self, mut line: isize) -> Result<isize, ()> {
        let last = self.q(0, line, 0)?;
        line += 1;
        let mut start = line;
        while line <= last {
            if header(self.q(2, line, 0)? as i32) {
                self.visible(start, line, true)?;
                line = if self.q(4, line, 0)? != 0 {
                    self.expand(line)?
                } else {
                    self.q(0, line, 0)?
                };
                start = line + 1;
            }
            line += 1;
        }
        if start <= last {
            self.visible(start, last, true)?;
        }
        Ok(last)
    }
    fn line(&self, mut line: isize, mut action: i32) -> Result<(), ()> {
        if line >= 0 {
            if action == 2 {
                if !header(self.q(2, line, 0)? as i32) {
                    line = self.q(7, line, 0)?;
                    if line < 0 {
                        return Ok(());
                    }
                }
                action = if self.q(4, line, 0)? != 0 { 0 } else { 1 };
            }
            if action == 0 {
                let last = self.q(0, line, 0)?;
                if last > line {
                    self.q(5, line, 0)?;
                    self.visible(line + 1, last, false)?;
                    let caret = self.q(12, 0, 0)?;
                    if caret > line && caret <= last {
                        self.q(11, 0, 0)?;
                    }
                }
            } else {
                if self.q(6, line, 0)? == 0 {
                    self.q(13, line, 0)?;
                    self.q(14, line, 0)?;
                }
                self.q(5, line, 1)?;
                self.expand(line)?;
            }
            self.q(15, 0, 0)?;
            self.q(16, 0, 0)?;
        }
        Ok(())
    }
    fn children(&self, mut line: isize, action: i32, level: i32) -> Result<(), ()> {
        let mut expanding = action == 1;
        if action == 2 {
            expanding = self.q(4, line, 0)? == 0;
        }
        self.q(1, line, number(level) as isize)?;
        self.set_expanded(line, expanding)?;
        if expanding && self.q(17, 0, 0)? == 0 {
            return Ok(());
        }
        let last = self.q(1, line, number(level) as isize)?;
        line += 1;
        self.visible(line, last, expanding)?;
        while line <= last {
            if header(self.q(2, line, 0)? as i32) {
                self.set_expanded(line, expanding)?;
            }
            line += 1;
        }
        self.q(15, 0, 0)?;
        self.q(16, 0, 0)?;
        Ok(())
    }
    fn contracted(&self, mut line: isize) -> Result<isize, ()> {
        while line < self.q(8, 0, 0)? {
            if self.q(4, line, 0)? == 0 && header(self.q(2, line, 0)? as i32) {
                return Ok(line);
            }
            line = self.q(9, line + 1, 0)?;
            if line < 0 {
                return Ok(-1);
            }
        }
        Ok(-1)
    }
    fn all(&self, action: i32) -> Result<(), ()> {
        let max = self.q(8, 0, 0)?;
        let contract_all = action & 4 != 0;
        let action = action & !4;
        let mut expanding = action == 1;
        if !expanding {
            let end = self.q(19, 0, 0)?;
            self.q(18, end, 0)?;
        }
        let mut line = 0;
        if action == 2 {
            while line < max {
                if header(self.q(2, line, 0)? as i32) {
                    expanding = self.q(4, line, 0)? == 0;
                    break;
                }
                line += 1;
            }
        }
        if expanding {
            self.visible(0, max - 1, true)?;
            self.q(20, 0, 0)?;
        } else {
            while line < max {
                let level = self.q(2, line, 0)? as i32;
                if header(level) {
                    if number(level) == 0x400 {
                        self.set_expanded(line, false)?;
                        let last = self.q(0, line, 0)?;
                        if last > line {
                            self.visible(line + 1, last, false)?;
                            if !contract_all {
                                line = last;
                            }
                        }
                    } else if contract_all {
                        self.set_expanded(line, false)?;
                    }
                }
                line += 1;
            }
        }
        self.q(15, 0, 0)?;
        self.q(16, 0, 0)?;
        Ok(())
    }
    fn changed(&self, line: isize, now: i32, previous: i32) -> Result<(), ()> {
        if header(now) {
            if !header(previous) {
                if self.q(5, line, 1)? != 0 {
                    self.q(10, 0, 0)?;
                }
                self.children(line, 1, previous)?;
            }
        } else if header(previous) {
            let before = line - 1;
            let before_level = self.q(2, before, 0)? as i32;
            if number(before_level) == number(now) && self.q(6, before, 0)? == 0 {
                let parent = self.q(7, before, 0)?;
                self.line(parent, 1)?;
            }
            if self.q(4, line, 0)? == 0 {
                if self.q(5, line, 1)? != 0 {
                    self.q(10, 0, 0)?;
                }
                self.children(line, 1, previous)?;
            }
        }
        if now & WHITE == 0 && number(previous) > number(now)
            && self.q(17, 0, 0)? != 0 {
                let parent = self.q(7, line, 0)?;
                if parent < 0 || self.q(4, parent, 0)? != 0 && self.q(6, parent, 0)? != 0 {
                    self.visible(line, line, true)?;
                    self.q(15, 0, 0)?;
                    self.q(16, 0, 0)?;
                }
            }
        if now & WHITE == 0 && number(previous) < number(now)
            && self.q(17, 0, 0)? != 0 {
                let parent = self.q(7, line, 0)?;
                if self.q(4, parent, 0)? == 0 && self.q(6, line, 0)? != 0 {
                    self.line(parent, 1)?;
                }
            }
        Ok(())
    }
    fn need(&self, position: isize, length: isize) -> Result<(), ()> {
        if self.q(21, 0, 0)? & 1 != 0 {
            let start = self.q(22, position, 0)?;
            let end = self.q(22, position.wrapping_add(length), 0)?;
            for line in start..=end {
                self.q(13, line, 0)?;
            }
        } else {
            self.q(23, position, length)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_folding(
    context: *mut c_void,
    kind: u32,
    a: isize,
    b: isize,
    c: isize,
    callback: Callback,
) -> isize {
    let e = Editor { context, callback };
    let result = match kind {
        0 => return e.expand(a).unwrap_or(0),
        1 => e.set_expanded(a, b != 0),
        2 => e.line(a, b as i32),
        3 => e.children(a, b as i32, c as i32),
        4 => return e.contracted(a).unwrap_or(-1),
        5 => e.all(b as i32),
        6 => e.changed(a, b as i32, c as i32),
        7 => e.need(a, b),
        _ => Ok(()),
    };
    let _ = result;
    0
}
