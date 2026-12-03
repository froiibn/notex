//! Selection invalidation, setting and caret-position transition algorithms.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Range, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
fn single(caret: Position) -> Range {
    Range {
        caret,
        anchor: caret,
    }
}
fn equal(a: Range, b: Range) -> bool {
    a.caret == b.caret && a.anchor == b.anchor
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, range: &mut Range) -> Result<isize, ()> {
        let mut result = 0;
        if unsafe { (self.callback)(self.context, op, a, b, range, &mut result) } {
            Ok(result)
        } else {
            Err(())
        }
    }
    fn query(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn get(&self, op: u32, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(op, index, 0, &mut range)?;
        Ok(range)
    }
    fn send(&self, op: u32, a: isize, mut range: Range) -> Result<(), ()> {
        self.call(op, a, 0, &mut range)?;
        Ok(())
    }
    fn finish(&self, line: isize) -> Result<(), ()> {
        self.query(10, 0, 0)?;
        let caret = self.query(11, 0, 0)?;
        self.query(12, caret, 0)?;
        if self.query(13, line, 0)? != 0 {
            self.query(14, 0, 0)?;
        }
        self.query(15, 0, 0)?;
        Ok(())
    }
    fn invalidate(&self, new: Range, mut whole: bool) -> Result<(), ()> {
        if self.query(5, 0, 0)? > 1
            || self.get(6, 0)?.anchor != new.anchor
            || self.query(16, 0, 0)? != 0
        {
            whole = true;
        }
        let main = self.get(6, 0)?;
        let mut first = main
            .caret
            .min(main.anchor)
            .position
            .min(new.caret.min(new.anchor).position);
        let mut last = (new.caret.position + 1).max(new.anchor.position);
        let main = self.get(6, 0)?;
        last = last.max(main.caret.max(main.anchor).position);
        if whole {
            let mut index = 0;
            while index < self.query(5, 0, 0)? {
                let range = self.get(22, index)?;
                first = first.min(range.caret.position);
                let range = self.get(22, index)?;
                first = first.min(range.anchor.position);
                let range = self.get(22, index)?;
                last = last.max(range.caret.position + 1);
                let range = self.get(22, index)?;
                last = last.max(range.anchor.position);
                index += 1;
            }
        }
        self.query(20, 0, 0)?;
        self.query(21, first, last)?;
        Ok(())
    }
    fn set(&self, kind: u32, mut new: Range) -> Result<(), ()> {
        if kind == 2 {
            let line = self.query(2, new.caret.position, 0)?;
            self.call(0, 0, 0, &mut new)?;
            new = single(new.caret);
            if self.query(5, 0, 0)? > 1 || !equal(self.get(6, 0)?, new) {
                self.send(7, 0, new)?;
            }
            self.query(19, 0, 0)?;
            self.send(8, 0, new)?;
            self.query(9, 0, 0)?;
            return self.finish(line);
        }
        self.call(0, 0, 0, &mut new)?;
        if kind == 0 {
            self.call(1, 0, 0, &mut new)?;
        }
        let line = self.query(2, new.caret.position, 0)?;
        if kind == 0 {
            if self.query(3, 0, 0)? == 3 {
                self.call(4, 0, 0, &mut new)?;
            }
            if self.query(5, 0, 0)? > 1 || !equal(self.get(6, 0)?, new) {
                self.send(7, 0, new)?;
            }
            self.send(8, 0, new)?;
            self.query(9, 0, 0)?;
        } else {
            if self.query(5, 0, 0)? > 1 || self.get(6, 0)?.caret != new.caret {
                self.send(7, 0, single(new.caret))?;
            }
            if self.query(16, 0, 0)? != 0 {
                let anchor = self.get(17, 0)?.anchor;
                self.send(
                    18,
                    0,
                    Range {
                        caret: new.caret,
                        anchor,
                    },
                )?;
                self.query(9, 0, 0)?;
            } else if self.query(3, 0, 0)? == 3 {
                new.anchor = self.get(6, 0)?.anchor;
                self.call(4, 0, 0, &mut new)?;
                self.send(8, 0, new)?;
            } else {
                let anchor = self.get(6, 0)?.anchor;
                self.send(
                    8,
                    0,
                    Range {
                        caret: new.caret,
                        anchor,
                    },
                )?;
            }
        }
        self.finish(line)
    }
    fn move_to(&self, mut new: Range, selection: isize, ensure: bool) -> Result<(), ()> {
        let previous = if self.query(5, 0, 0)? == 1 && self.query(23, 0, 0)? != 0 {
            self.get(24, 0)?.caret
        } else {
            Position {
                position: -1,
                virtual_space: 0,
            }
        };
        let delta = new.caret.position - self.query(11, 0, 0)?;
        self.call(0, 0, 0, &mut new)?;
        self.call(25, delta, 0, &mut new)?;
        if self.query(26, 0, 0)? == 0 && self.query(16, 0, 0)? != 0 && selection == 1 {
            self.send(7, 1, single(new.caret))?;
            self.query(27, 0, 0)?;
        }
        if self.query(16, 0, 0)? == 0 && selection == 2 {
            let main = self.get(6, 0)?;
            self.send(7, 0, main)?;
            let main = self.get(6, 0)?;
            self.query(19, 0, 0)?;
            self.send(18, 0, main)?;
        }
        if selection != 0 {
            self.query(28, selection, 0)?;
        }
        if selection != 0 || self.query(29, 0, 0)? != 0 {
            self.send(30, 0, single(new.caret))?;
        } else {
            self.send(31, 0, single(new.caret))?;
        }
        self.send(
            32,
            isize::from(ensure),
            Range {
                caret: new.caret,
                anchor: previous,
            },
        )?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_selection_core(
    context: *mut c_void,
    kind: u32,
    flags: isize,
    range: *const Range,
    callback: Callback,
) {
    let Some(range) = (unsafe { range.as_ref() }) else {
        return;
    };
    let editor = Editor { context, callback };
    let _ = match kind {
        0..=2 => editor.set(kind, *range),
        3 => editor.invalidate(*range, flags != 0),
        4 => editor.move_to(*range, flags & 7, flags & 8 != 0),
        _ => Err(()),
    };
}
