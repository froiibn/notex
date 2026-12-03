//! Character/word/home/end motion and stream selection extension policy.
#![allow(non_upper_case_globals)]
use std::ffi::c_void;
#[allow(dead_code)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct Position {
    pub position: isize,
    pub virtual_space: isize,
}
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Range {
    pub caret: Position,
    pub anchor: Position,
}
impl Range {
    fn single(caret: Position) -> Self {
        Self {
            caret,
            anchor: caret,
        }
    }
    fn start(self) -> Position {
        self.caret.min(self.anchor)
    }
    fn end(self) -> Position {
        self.caret.max(self.anchor)
    }
}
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
    fn query(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn position(&self, message: i32, mut caret: Position) -> Result<Position, ()> {
        use message::*;
        let position = match message {
            CharLeft | CharLeftExtend => {
                if caret.virtual_space != 0 {
                    caret.virtual_space = (caret.virtual_space - 1).max(0)
                } else if self.query(0, 0, 0)? & 4 == 0 || self.query(1, caret.position, 0)? == 0 {
                    caret.position -= 1;
                }
                return Ok(caret);
            }
            CharRight | CharRightExtend => {
                if self.query(0, 0, 0)? & 2 != 0 && self.query(2, caret.position, 0)? != 0 {
                    caret.virtual_space += 1
                } else {
                    caret.position += 1
                }
                return Ok(caret);
            }
            WordLeft | WordLeftExtend => self.query(3, caret.position, -1)?,
            WordRight | WordRightExtend => self.query(3, caret.position, 1)?,
            WordLeftEnd | WordLeftEndExtend => self.query(4, caret.position, -1)?,
            WordRightEnd | WordRightEndExtend => self.query(4, caret.position, 1)?,
            WordPartLeft | WordPartLeftExtend => self.query(5, caret.position, 0)?,
            WordPartRight | WordPartRightExtend => self.query(6, caret.position, 0)?,
            Home | HomeExtend => self.query(7, caret.position, 0)?,
            HomeDisplay | HomeDisplayExtend => self.query(8, caret.position, 1)?,
            HomeWrap | HomeWrapExtend => self.query(9, caret.position, 0)?,
            VCHome | VCHomeExtend => self.query(10, caret.position, 0)?,
            VCHomeDisplay | VCHomeDisplayExtend => self.query(11, caret.position, 0)?,
            VCHomeWrap | VCHomeWrapExtend => self.query(12, caret.position, 0)?,
            LineEnd | LineEndExtend => self.query(13, caret.position, 0)?,
            LineEndDisplay | LineEndDisplayExtend => self.query(8, caret.position, 0)?,
            LineEndWrap | LineEndWrapExtend => self.query(14, caret.position, 0)?,
            _ => return Ok(caret),
        };
        Ok(Position {
            position,
            virtual_space: 0,
        })
    }
    fn selection(&self, message: i32, index: isize) -> Result<Range, ()> {
        use message::*;
        let mut range = Range::default();
        self.call(15, index, 0, &mut range)?;
        let start = range.caret;
        let moved = self.position(message, start)?;
        range = Range::single(moved);
        self.call(16, if moved < start { -1 } else { 1 }, 0, &mut range)?;
        let caret = range.caret;
        match message {
            CharLeft | CharRight => {
                self.call(15, index, 0, &mut range)?;
                return Ok(Range::single(if range.caret == range.anchor {
                    caret
                } else if message == CharLeft {
                    range.start()
                } else {
                    range.end()
                }));
            }
            WordLeft | WordRight | WordLeftEnd | WordRightEnd | WordPartLeft | WordPartRight
            | Home | HomeDisplay | HomeWrap | VCHome | VCHomeDisplay | VCHomeWrap | LineEnd
            | LineEndDisplay | LineEndWrap => return Ok(Range::single(caret)),
            _ => {}
        }
        self.call(15, index, 0, &mut range)?;
        let result = Range {
            caret,
            anchor: range.anchor,
        };
        let mut sent = result;
        self.call(17, index, 0, &mut sent)?;
        Ok(result)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_navigation(
    context: *mut c_void,
    kind: u32,
    message: i32,
    index: isize,
    range: *mut Range,
    callback: Callback,
) {
    let Some(range) = (unsafe { range.as_mut() }) else {
        return;
    };
    let editor = Editor { context, callback };
    let result = if kind == 0 {
        editor.position(message, range.caret).map(Range::single)
    } else {
        editor.selection(message, index)
    };
    if let Ok(result) = result {
        *range = result;
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_editor_move_message(kind: u32, message: i32, rectangle: bool) -> i32 {
    use message::*;
    match kind {
        0 => match message {
            CharLeft => CharLeftExtend,
            CharRight => CharRightExtend,
            WordLeft => WordLeftExtend,
            WordRight => WordRightExtend,
            WordLeftEnd => WordLeftEndExtend,
            WordRightEnd => WordRightEndExtend,
            WordPartLeft => WordPartLeftExtend,
            WordPartRight => WordPartRightExtend,
            Home => HomeExtend,
            HomeDisplay => HomeDisplayExtend,
            HomeWrap => HomeWrapExtend,
            VCHome => VCHomeExtend,
            VCHomeDisplay => VCHomeDisplayExtend,
            VCHomeWrap => VCHomeWrapExtend,
            LineEnd => LineEndExtend,
            LineEndDisplay => LineEndDisplayExtend,
            LineEndWrap => LineEndWrapExtend,
            _ => message,
        },
        1 => {
            if matches!(
                message,
                CharLeft
                    | CharLeftExtend
                    | CharLeftRectExtend
                    | WordLeft
                    | WordLeftExtend
                    | WordLeftEnd
                    | WordLeftEndExtend
                    | WordPartLeft
                    | WordPartLeftExtend
                    | Home
                    | HomeExtend
                    | HomeDisplay
                    | HomeDisplayExtend
                    | HomeWrap
                    | HomeWrapExtend
                    | VCHome
                    | VCHomeExtend
                    | VCHomeDisplay
                    | VCHomeDisplayExtend
                    | VCHomeWrap
                    | VCHomeWrapExtend
            ) {
                -1
            } else {
                1
            }
        }
        2 => i32::from(
            matches!(
                message,
                CharLeftRectExtend
                    | CharRightRectExtend
                    | HomeRectExtend
                    | VCHomeRectExtend
                    | LineEndRectExtend
            ) || rectangle
                && matches!(
                    message,
                    CharLeftExtend | CharRightExtend | HomeExtend | VCHomeExtend | LineEndExtend
                ),
        ),
        _ => 0,
    }
}
