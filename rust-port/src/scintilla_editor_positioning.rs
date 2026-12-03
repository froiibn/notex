//! Document clamping, protected styles, folded-line visibility and sticky X.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
pub type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
impl Editor {
    fn query(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn clamp(&self, mut position: Position) -> Result<Position, ()> {
        if position.position < 0 {
            return Ok(Position {
                position: 0,
                virtual_space: 0,
            });
        }
        if position.position > self.query(0, 0, 0)? {
            return Ok(Position {
                position: self.query(0, 0, 0)?,
                virtual_space: 0,
            });
        }
        if self.query(1, position.position, 0)? == 0 {
            position.virtual_space = 0;
        }
        Ok(position)
    }
    fn outside(
        &self,
        mut position: Position,
        direction: isize,
        _line_end: bool,
    ) -> Result<Position, ()> {
        let moved = self.query(2, position.position, direction)?;
        if moved != position.position {
            position = Position {
                position: moved,
                virtual_space: 0,
            };
        }
        if self.query(3, 0, 0)? != 0 {
            if direction > 0 {
                if position.position > 0 && self.query(4, position.position - 1, 0)? != 0 {
                    while position.position < self.query(0, 0, 0)?
                        && self.query(4, position.position, 0)? != 0
                    {
                        position.position += 1;
                    }
                }
            } else if direction < 0 && self.query(4, position.position, 0)? != 0 {
                while position.position > 0 && self.query(4, position.position - 1, 0)? != 0 {
                    position.position -= 1;
                }
            }
        }
        Ok(position)
    }
    fn visible(&self, position: Position, direction: isize) -> Result<Position, ()> {
        let position = self.clamp(position)?;
        let position = self.outside(position, direction, true)?;
        let line = self.query(5, position.position, 0)?;
        if self.query(6, line, 0)? != 0 {
            return Ok(position);
        }
        let display = self.query(7, line, 0)?;
        let maximum = self.query(8, 0, 0)?;
        let display = (display - if direction > 0 { 0 } else { 1 }).clamp(0, maximum);
        let doc = self.query(9, display, 0)?;
        let target = self.query(if direction > 0 { 10 } else { 11 }, doc, 0)?;
        Ok(Position {
            position: target,
            virtual_space: 0,
        })
    }
    fn last_x(&self) -> Result<Position, ()> {
        let x = self.query(12, 0, 0)?;
        let offset = self.query(13, 0, 0)?;
        self.query(14, x + offset, 0)?;
        Ok(Position::default())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_positioning(
    context: *mut c_void,
    kind: u32,
    direction: isize,
    line_end: bool,
    range: *mut Range,
    callback: Callback,
) {
    let Some(range) = (unsafe { range.as_mut() }) else {
        return;
    };
    let editor = Editor { context, callback };
    let result = match kind {
        0 => editor.clamp(range.caret),
        1 => editor.outside(range.caret, direction, line_end),
        2 => editor.visible(range.caret, direction),
        3 => editor.last_x(),
        _ => Err(()),
    };
    if let Ok(caret) = result {
        range.caret = caret;
    }
}
