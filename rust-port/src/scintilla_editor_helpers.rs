//! Protection scans, virtual space realization and saved selection restoration.
use crate::scintilla_editor_navigation::{Callback, Position, Range};
use std::ffi::c_void;
pub type Insert = unsafe extern "C" fn(*mut c_void, isize, *const u8, usize, *mut isize) -> bool;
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
    fn position(&self) -> Result<Position, ()> {
        let mut r = Range::default();
        self.call(20, 0, 0, &mut r)?;
        Ok(r.caret)
    }
    fn protected(&self, mut start: isize, mut end: isize) -> Result<bool, ()> {
        if self.q(0, 0, 0)? != 0 {
            if start > end {
                std::mem::swap(&mut start, &mut end);
            }
            for p in start..end {
                if self.q(1, p, 0)? != 0 {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    fn selection_protected(&self) -> Result<bool, ()> {
        let mut index = 0;
        while index < self.q(2, 0, 0)? {
            let mut r = Range::default();
            self.call(3, index, 0, &mut r)?;
            if self.call(4, 0, 0, &mut r)? != 0 {
                return Ok(true);
            }
            index += 1;
        }
        Ok(false)
    }
    fn realize(&self, insert: Insert) -> Result<Position, ()> {
        if self.position()?.virtual_space == 0 {
            return self.position();
        }
        let line = self.q(21, self.position()?.position, 0)?;
        let indent = self.q(22, line, 0)?;
        if indent == self.position()?.position {
            let indentation = self.q(23, line, 0)?;
            let indentation = indentation + self.position()?.virtual_space;
            return Ok(Position {
                position: self.q(24, line, indentation)?,
                virtual_space: 0,
            });
        }
        let spaces = vec![b' '; self.position()?.virtual_space as usize];
        let mut length = 0;
        if !unsafe {
            insert(
                self.context,
                self.position()?.position,
                spaces.as_ptr(),
                spaces.len(),
                &mut length,
            )
        } {
            return Err(());
        }
        Ok(Position {
            position: self.position()?.position + length,
            virtual_space: 0,
        })
    }
    fn serialized(&self, present: bool) -> Result<(), ()> {
        if present {
            self.q(30, 0, 0)?;
            self.q(31, 0, 0)?;
            self.q(32, 0, 0)?;
            self.q(33, 0, 0)?;
        }
        Ok(())
    }
    fn restore(&self, mut position: isize, history: isize) -> Result<(), ()> {
        self.q(40, 0, 0)?;
        if self.q(41, 0, 0)? != 0 && self.q(42, 0, 0)? != 0 {
            let index = self.q(43, 0, 0)? + isize::from(history == 0);
            if self.q(44, index, history)? != 0 {
                if self.q(45, 0, 0)? != 0 {
                    self.q(46, 0, 0)?;
                }
                self.q(47, 0, 0)?;
                if self.q(48, 0, 0)? != 0 {
                    let main = self.q(49, 0, 0)?;
                    self.q(50, 0, 0)?;
                    if main < self.q(51, 0, 0)? {
                        self.q(52, main, 0)?;
                    }
                }
                position = -1;
                self.q(33, 0, 0)?;
            }
            self.q(55, 0, 0)?;
        }
        if position >= 0 {
            self.q(53, position, 0)?;
        }
        self.q(54, 0, 0)?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_helper_protected(
    context: *mut c_void,
    start: isize,
    end: isize,
    selection: bool,
    callback: Callback,
) -> bool {
    let e = Editor { context, callback };
    (if selection {
        e.selection_protected()
    } else {
        e.protected(start, end)
    })
    .unwrap_or(false)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_helper_realize(
    context: *mut c_void,
    range: *mut Range,
    callback: Callback,
    insert: Insert,
) {
    if let Ok(position) = (Editor { context, callback }).realize(insert) {
        unsafe { (*range).caret = position };
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_helper_state(
    context: *mut c_void,
    kind: u32,
    argument: isize,
    history: isize,
    callback: Callback,
) {
    let e = Editor { context, callback };
    let _ = if kind == 0 {
        e.serialized(argument != 0)
    } else {
        e.restore(argument, history)
    };
}
