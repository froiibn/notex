//! Selection undo snapshots, history commands and selection convenience policy.
use crate::scintilla_editor_navigation::{Callback, Range};
use std::ffi::c_void;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
impl Editor {
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut Range::default(), &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn run(&self, kind: u32, a: isize, b: isize) -> Result<bool, ()> {
        match kind {
            0 => {
                self.q(0, 0, 0)?;
                if self.q(1, 0, 0)? != 0 {
                    self.q(2, a, 0)?;
                    self.q(3, 1, 0)?;
                }
            }
            1 => {
                self.q(0, 0, 0)?;
                if self.q(1, 0, 0)? != 0 && self.q(4, 0, 0)? == 0 {
                    self.q(5, a, 0)?;
                }
            }
            2 => {
                if self.q(6, 0, 0)? != 0 && self.q(7, 0, 0)? == 0 {
                    self.q(0, 0, 0)?;
                    if self.q(1, 0, 0)? != 0 {
                        self.q(8, 0, 0)?;
                        self.q(3, 0, 0)?;
                    }
                }
            }
            3 => {
                if self.q(10, 0, 0)? != 0 {
                    self.q(11, 0, 0)?;
                    self.q(12, 0, 0)?;
                }
            }
            4 => {
                if self.q(13, 0, 0)? != 0 {
                    self.q(14, 0, 0)?;
                }
            }
            5 => return Ok(self.q(15, 0, 0)? == 0 && self.q(16, 0, 0)? == 0),
            6 => {
                self.q(17, 0, 0)?;
                let end = self.q(18, 0, 0)?;
                self.q(19, 0, end)?;
                self.q(20, 0, 0)?;
            }
            7 => {
                let mut line = a;
                if line > self.q(21, 0, 0)? {
                    line = self.q(21, 0, 0)?;
                }
                line = line.max(0);
                let position = self.q(22, line, 0)?;
                self.q(23, position, 0)?;
                self.q(24, 0, 0)?;
                self.q(25, 0, 0)?;
            }
            8 => {
                self.q(26, a, b)?;
                self.q(19, a, b)?;
            }
            _ => {}
        }
        Ok(true)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_history(
    context: *mut c_void,
    kind: u32,
    a: isize,
    b: isize,
    callback: Callback,
) -> bool {
    Editor { context, callback }
        .run(kind, a, b)
        .unwrap_or(false)
}
