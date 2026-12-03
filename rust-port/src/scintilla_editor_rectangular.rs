//! Rectangular selection expansion and thin-selection endpoint planning.
use crate::scintilla_editor_navigation::Range;
use std::ffi::c_void;
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Range, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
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
    fn query(&self, op: u32, a: isize) -> Result<isize, ()> {
        self.call(op, a, 0, &mut Range::default())
    }
    fn get(&self, op: u32, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(op, index, 0, &mut range)?;
        Ok(range)
    }
    fn expand(&self) -> Result<(), ()> {
        if self.query(0, 0)? == 0 {
            return Ok(());
        }
        let anchor = self.get(1, 0)?.anchor;
        let mut range = Range {
            caret: anchor,
            anchor,
        };
        let x_anchor = self.call(2, 0, 0, &mut range)?;
        let caret = self.get(1, 0)?.caret;
        range = Range {
            caret,
            anchor: caret,
        };
        let mut x_caret = self.call(2, 0, 0, &mut range)?;
        if self.query(3, 0)? == 4 {
            x_caret = x_anchor;
        }
        let anchor = self.get(1, 0)?.anchor;
        let first = self.query(4, anchor.position)?;
        let caret = self.get(1, 0)?.caret;
        let last = self.query(4, caret.position)?;
        let increment = if last > first { 1 } else { -1 };
        self.query(5, 0)?;
        let mut line = first;
        while line != last + increment {
            let mut range = Range::default();
            range.anchor.position = x_anchor;
            self.call(6, line, x_caret, &mut range)?;
            if self.query(7, 0)? & 1 == 0 {
                range.caret.virtual_space = 0;
                range.anchor.virtual_space = 0;
            }
            self.call(if line == first { 8 } else { 9 }, 0, 0, &mut range)?;
            line += increment;
        }
        Ok(())
    }
    fn thin(&self) -> Result<(), ()> {
        if self.query(0, 0)? != 0 {
            self.query(10, 0)?;
            let original = self.get(1, 0)?;
            let count = self.query(13, 0)?;
            let last = self.get(14, count - 1)?;
            let first = self.get(14, 0)?;
            let mut range = if original.caret < original.anchor {
                Range {
                    caret: last.caret,
                    anchor: first.anchor,
                }
            } else {
                Range {
                    caret: last.anchor,
                    anchor: first.caret,
                }
            };
            self.call(11, 0, 0, &mut range)?;
            self.query(12, 0)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_rectangular(
    context: *mut c_void,
    kind: u32,
    callback: Callback,
) {
    let editor = Editor { context, callback };
    let _ = if kind == 0 {
        editor.expand()
    } else {
        editor.thin()
    };
}
