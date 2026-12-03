//! Horizontal and vertical multi/rectangular-selection command control flow.
#![allow(non_upper_case_globals)]
use crate::scintilla_editor_navigation::{Position, Range, notex_editor_move_message};
use std::ffi::c_void;
#[allow(dead_code)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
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
fn position(position: isize) -> Position {
    Position {
        position,
        virtual_space: 0,
    }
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
    fn query(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn range(&self, op: u32, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(op, index, 0, &mut range)?;
        Ok(range)
    }
    fn send(&self, op: u32, index: isize, mut range: Range) -> Result<(), ()> {
        self.call(op, index, 0, &mut range)?;
        Ok(())
    }
    fn visible(&self, caret: Position, direction: isize) -> Result<Position, ()> {
        let mut range = single(caret);
        self.call(16, direction, 0, &mut range)?;
        Ok(range.caret)
    }
    fn up_down(&self, caret: Position, direction: isize, last_x: isize) -> Result<Position, ()> {
        let mut range = single(caret);
        self.call(28, direction, last_x, &mut range)?;
        self.visible(range.caret, direction)
    }
    fn horizontal(&self, mut command: i32) -> Result<(), ()> {
        use message::*;
        if self.query(0, 0, 0)? == 3 {
            return Ok(());
        }
        if self.query(1, 0, 0)? != 0 {
            command = notex_editor_move_message(0, command, false);
        }
        if self.query(2, 0, 0)? == 0 && self.query(3, 0, 0)? == 0 {
            let range = self.range(4, 0)?;
            self.send(5, 0, range)?;
        }
        self.query(6, 0, 0)?;
        let rectangle = self.query(3, 0, 0)? != 0 && self.query(1, 0, 0)? != 0;
        if notex_editor_move_message(2, command, rectangle) != 0 {
            let base = self.range(if self.query(3, 0, 0)? != 0 { 8 } else { 4 }, 0)?;
            if self.query(3, 0, 0)? == 0 {
                self.query(7, 0, 0)?;
            }
            let mut caret = base.caret;
            match command {
                CharLeftRectExtend | CharLeftExtend => {
                    if self.query(10, caret.position, 0)? != 0 && caret.virtual_space != 0 {
                        caret.virtual_space -= 1;
                    } else if self.query(9, 0, 0)? & 4 == 0
                        || self.query(11, caret.position, 0)? == 0
                    {
                        caret = position(caret.position - 1);
                    }
                }
                CharRightRectExtend | CharRightExtend => {
                    if self.query(9, 0, 0)? & 1 != 0 && {
                        let main = self.query(12, 0, 0)?;
                        self.query(10, main, 0)? != 0
                    } {
                        caret.virtual_space += 1;
                    } else {
                        caret = position(caret.position + 1);
                    }
                }
                HomeRectExtend | HomeExtend => {
                    caret = position(self.query(13, caret.position, 0)?)
                }
                VCHomeRectExtend | VCHomeExtend => {
                    caret = position(self.query(14, caret.position, 0)?)
                }
                LineEndRectExtend | LineEndExtend => {
                    caret = position(self.query(15, caret.position, 0)?)
                }
                _ => {}
            }
            let moved = self.visible(caret, if caret < base.caret { -1 } else { 1 })?;
            self.query(17, 2, 0)?;
            self.send(
                18,
                0,
                Range {
                    caret: moved,
                    anchor: base.anchor,
                },
            )?;
            self.query(19, 0, 0)?;
        } else if self.query(3, 0, 0)? != 0 {
            let limits = self.range(20, 0)?;
            let mut caret = if notex_editor_move_message(1, command, false) > 0 {
                limits.caret
            } else {
                limits.anchor
            };
            match command {
                Home => caret = position(self.query(13, caret.position, 0)?),
                VCHome => caret = position(self.query(14, caret.position, 0)?),
                LineEnd => caret = position(self.query(15, caret.position, 0)?),
                _ => {}
            }
            self.query(17, 1, 0)?;
            self.send(5, 0, single(caret))?;
        } else {
            if self.query(21, 0, 0)? == 0 {
                self.query(6, 0, 0)?;
                self.query(7, 0, 0)?;
            }
            let mut index = 0;
            while index < self.query(22, 0, 0)? {
                let mut range = Range::default();
                self.call(23, command as isize, index, &mut range)?;
                self.send(24, index, range)?;
                index += 1;
            }
        }
        self.query(25, 0, 0)?;
        let main = self.range(4, 0)?;
        self.send(
            26,
            0,
            Range {
                caret: main.caret,
                anchor: position(-1),
            },
        )?;
        self.query(6, 0, 0)?;
        self.query(27, 0, 0)?;
        Ok(())
    }
    fn vertical(&self, direction: isize, mut selection: isize) -> Result<(), ()> {
        if selection == 0 && self.query(1, 0, 0)? != 0 {
            selection = if self.query(3, 0, 0)? == 0 { 1 } else { 2 };
        }
        let mut caret = self.range(4, 0)?.caret;
        if self.query(3, 0, 0)? != 0 {
            caret = if selection == 0 {
                let limits = self.range(20, 0)?;
                if direction > 0 {
                    limits.caret
                } else {
                    limits.anchor
                }
            } else {
                self.range(8, 0)?.caret
            };
        }
        if selection == 2 {
            let base = self.range(if self.query(3, 0, 0)? != 0 { 8 } else { 4 }, 0)?;
            if self.query(3, 0, 0)? == 0 {
                self.query(6, 0, 0)?;
                self.query(7, 0, 0)?;
            }
            let last = self.query(29, 0, 0)?;
            let moved = self.up_down(caret, direction, last)?;
            self.query(17, 2, 0)?;
            self.send(
                18,
                0,
                Range {
                    caret: moved,
                    anchor: base.anchor,
                },
            )?;
            self.query(19, 0, 0)?;
            self.send(
                26,
                0,
                Range {
                    caret: moved,
                    anchor: caret,
                },
            )?;
        } else if self.query(0, 0, 0)? == 3 && self.query(1, 0, 0)? != 0 {
            let moved = self.up_down(caret, direction, -1)?;
            let anchor = self.range(4, 0)?.anchor;
            self.send(
                31,
                0,
                Range {
                    caret: moved,
                    anchor,
                },
            )?;
        } else {
            self.query(6, 0, 0)?;
            if self.query(21, 0, 0)? == 0 || self.query(3, 0, 0)? != 0 {
                self.query(7, 0, 0)?;
            }
            self.query(17, 1, 0)?;
            let mut index = 0;
            while index < self.query(22, 0, 0)? {
                let last = if index == self.query(30, 0, 0)? {
                    self.query(29, 0, 0)?
                } else {
                    -1
                };
                let now = self.range(32, index)?.caret;
                let moved = self.up_down(now, direction, last)?;
                let range = if selection == 1 {
                    Range {
                        caret: moved,
                        anchor: self.range(32, index)?.anchor,
                    }
                } else {
                    single(moved)
                };
                self.send(24, index, range)?;
                index += 1;
            }
            self.query(25, 0, 0)?;
            let main = self.range(4, 0)?;
            self.send(
                26,
                0,
                Range {
                    caret: main.caret,
                    anchor: caret,
                },
            )?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_caret_policy(
    context: *mut c_void,
    kind: u32,
    a: i32,
    b: i32,
    callback: Callback,
) {
    let editor = Editor { context, callback };
    let _ = if kind == 0 {
        editor.horizontal(a)
    } else {
        editor.vertical(a as isize, b as isize)
    };
}
