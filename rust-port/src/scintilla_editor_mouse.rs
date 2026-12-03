//! Button-down/up selection state machines and notification ordering.
use crate::{
    scintilla_editor_navigation::{Position, Range},
    scintilla_editor_pointer::Point,
};
use std::ffi::c_void;
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Frame {
    pub range: Range,
    pub point: Point,
    pub value: isize,
}
pub type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
fn at(position: isize) -> Position {
    Position {
        position,
        virtual_space: 0,
    }
}
fn single(caret: Position) -> Range {
    Range {
        caret,
        anchor: caret,
    }
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, frame: &mut Frame) -> Result<isize, ()> {
        if unsafe { (self.callback)(self.context, op, a, b, frame) } {
            Ok(frame.value)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Frame::default())
    }
    fn point(&self, op: u32, a: isize, point: Point) -> Result<isize, ()> {
        self.call(
            op,
            a,
            0,
            &mut Frame {
                point,
                ..Frame::default()
            },
        )
    }
    fn get_point(&self, op: u32) -> Result<Point, ()> {
        let mut frame = Frame::default();
        self.call(op, 0, 0, &mut frame)?;
        Ok(frame.point)
    }
    fn range(&self, op: u32, index: isize) -> Result<Range, ()> {
        let mut frame = Frame::default();
        self.call(op, index, 0, &mut frame)?;
        Ok(frame.range)
    }
    fn send(&self, op: u32, a: isize, b: isize, range: Range) -> Result<isize, ()> {
        self.call(
            op,
            a,
            b,
            &mut Frame {
                range,
                ..Frame::default()
            },
        )
    }
    fn location(&self, point: Point, flags: isize) -> Result<Position, ()> {
        let mut frame = Frame {
            point,
            ..Frame::default()
        };
        self.call(3, flags, 0, &mut frame)?;
        Ok(frame.range.caret)
    }
    fn outside(&self, position: Position, direction: isize) -> Result<Position, ()> {
        let mut frame = Frame {
            range: single(position),
            ..Frame::default()
        };
        self.call(5, direction, 0, &mut frame)?;
        Ok(frame.range.caret)
    }
    fn line_mode(&self) -> Result<isize, ()> {
        Ok(if self.q(24, 0, 0)? != 0 && self.q(25, 0, 0)? & 1 != 0 {
            2
        } else {
            3
        })
    }
    fn line_selection(&self, caret: isize, anchor: isize, whole: bool) -> Result<(), ()> {
        self.call(
            40,
            caret,
            anchor,
            &mut Frame {
                value: isize::from(whole),
                ..Frame::default()
            },
        )?;
        Ok(())
    }
    fn finish_x(&self, point: Point) -> Result<(), ()> {
        let offset = self.q(68, 0, 0)?;
        self.q(69, point.x as i32 as isize + offset, 0)?;
        Ok(())
    }
    fn down(&self, point: Point, time: u32, modifiers: i32) -> Result<(), ()> {
        self.point(0, 0, point)?;
        self.point(1, 0, point)?;
        let control = modifiers & 2 != 0;
        let shift = modifiers & 1 != 0;
        let alt = modifiers & 4 != 0;
        let virtual_space = self.q(2, 0, 0)? & if alt { 1 } else { 2 } != 0;
        let click = self.location(point, if virtual_space { 4 } else { 0 })?;
        let main = self.q(4, 0, 0)?;
        let position = self.outside(click, main - click.position)?;
        let character = self.location(point, 2)?;
        let character = self.outside(character, -1)?;
        self.q(6, 0, 0)?;
        self.q(7, 0, 0)?;
        if self.point(8, modifiers as isize, point)? != 0 {
            return Ok(());
        }
        self.q(9, position.position, modifiers as isize)?;
        let previous = self.q(10, 0, 0)? as u32;
        let double_time = self.q(11, 0, 0)? as u32;
        let multi = if time < previous.wrapping_add(double_time) {
            let last = self.get_point(12)?;
            let threshold = self.get_point(13)?;
            !((last.x - point.x).abs() > threshold.x || (last.y - point.y).abs() > threshold.y)
        } else {
            false
        };
        self.q(14, time as isize, 0)?;
        self.point(15, 0, point)?;
        let margin = self.point(16, 0, point)? != 0;
        if control && margin {
            self.q(17, 0, 0)?;
            return Ok(());
        }
        if shift && !margin {
            self.send(18, 0, 0, single(position))?;
        }
        if multi {
            self.q(19, 1, 0)?;
            if !control || self.q(20, 0, 0)? == 0 || {
                let unit = self.q(21, 0, 0)?;
                unit != 0 && self.q(21, 0, 0)? != 1
            } {
                self.q(23, position.position, 0)?;
            }
            let mut double = false;
            if margin {
                if self.q(21, 0, 0)? == 2 {
                    self.q(22, 3, 0)?;
                } else if self.q(21, 0, 0)? != 2 && self.q(21, 0, 0)? != 3 {
                    let unit = self.line_mode()?;
                    self.q(22, unit, 0)?;
                }
            } else if self.q(21, 0, 0)? == 0 {
                self.q(22, 1, 0)?;
                double = true;
            } else if self.q(21, 0, 0)? == 1 {
                self.q(22, 3, 0)?;
            } else {
                self.q(22, 0, 0)?;
                let main = self.q(4, 0, 0)?;
                self.q(26, main, 0)?;
            }
            let unit = self.q(21, 0, 0)?;
            if unit == 1 {
                let mut character_position = self.q(27, 0, 0)?;
                if self.q(4, 0, 0)? == self.q(27, 0, 0)? {
                    character_position = self.point(28, 2, point)?;
                    character_position = self.q(29, character_position, -1)?;
                }
                let (first, last);
                if self.q(4, 0, 0)? >= self.q(27, 0, 0)? && self.q(30, character_position, 0)? == 0
                {
                    let next = self.q(31, character_position + 1, 1)?;
                    first = self.q(32, next, -1)?;
                    last = self.q(32, character_position, 1)?;
                } else if character_position > self.q(33, character_position, 0)? {
                    first = self.q(32, character_position, -1)?;
                    last = self.q(32, first, 1)?;
                } else {
                    first = character_position;
                    last = character_position;
                }
                self.q(34, first, 0)?;
                self.q(35, last, 0)?;
                let main = self.q(4, 0, 0)?;
                self.q(36, main, 0)?;
                let initial = self.q(89, 0, 0)?;
                self.q(37, initial, 0)?;
            } else if matches!(unit, 2 | 3) {
                self.q(38, position.position, 0)?;
                let anchor = self.q(39, 0, 0)?;
                let current = self.q(39, 0, 0)?;
                let whole = self.q(21, 0, 0)? == 3;
                self.line_selection(current, anchor, whole)?;
            } else {
                let main = self.q(4, 0, 0)?;
                self.q(23, main, 0)?;
            }
            if double {
                self.point(41, modifiers as isize, point)?;
                if self.q(42, character.position, 0)? != 0 {
                    self.q(43, character.position, modifiers as isize)?;
                }
            }
        } else if margin {
            if self.q(44, 0, 0)? != 0 || self.q(45, 0, 0)? > 1 {
                self.q(46, 0, 0)?;
                self.q(47, 0, 0)?;
            }
            self.q(48, 1, 0)?;
            if !shift {
                self.q(38, position.position, 0)?;
                let unit = self.line_mode()?;
                self.q(22, unit, 0)?;
                let anchor = self.q(39, 0, 0)?;
                let current = self.q(39, 0, 0)?;
                let whole = self.q(21, 0, 0)? == 3;
                self.line_selection(current, anchor, whole)?;
            } else {
                let anchor = if self.q(49, 0, 0)? > self.q(4, 0, 0)? {
                    self.q(49, 0, 0)? - 1
                } else {
                    self.q(49, 0, 0)?
                };
                self.q(38, anchor, 0)?;
                if self.q(50, 0, 0)? != 0 || {
                    let unit = self.q(21, 0, 0)?;
                    unit != 2 && self.q(21, 0, 0)? != 3
                } {
                    let unit = self.line_mode()?;
                    self.q(22, unit, 0)?;
                }
                let anchor = self.q(39, 0, 0)?;
                let whole = self.q(21, 0, 0)? == 3;
                self.line_selection(position.position, anchor, whole)?;
            }
            self.send(51, 0, 0, single(at(-1)))?;
            self.q(19, 1, 0)?;
        } else {
            if self.point(52, 0, point)? != 0 {
                self.q(53, character.position, modifiers as isize)?;
                self.q(54, character.position, 0)?;
            }
            if !shift {
                let part = self.point(55, 0, point)?;
                if part >= 0 {
                    if self.q(20, 0, 0)? != 0 && control {
                        if self.q(45, 0, 0)? > 1 {
                            self.q(56, part, 0)?;
                            return Ok(());
                        }
                        self.send(57, 0, 0, single(position))?;
                    }
                    if self.q(58, 0, 0)? != 0 {
                        let range = self.range(59, part)?;
                        if range.caret != range.anchor {
                            self.q(6, 1, 0)?;
                        }
                    }
                }
            }
            self.q(19, 1, 0)?;
            if self.q(60, 0, 0)? != 1 {
                self.send(51, 0, 0, single(at(-1)))?;
                if !shift {
                    if control && self.q(20, 0, 0)? != 0 {
                        let range = single(position);
                        self.send(61, 0, 0, range)?;
                        self.send(62, 1, 0, range)?;
                    } else {
                        self.send(62, 1, 0, single(position))?;
                        if self.q(45, 0, 0)? > 1 {
                            self.q(63, 0, 0)?;
                        }
                        if self.q(45, 0, 0)? > 1 || self.q(87, 0, 0)? != 1 {
                            self.q(47, 0, 0)?;
                        }
                        self.q(48, if alt { 2 } else { 1 }, 0)?;
                        self.send(57, 0, 0, single(position))?;
                    }
                }
                let anchor = if shift {
                    self.range(if self.q(44, 0, 0)? != 0 { 64 } else { 65 }, 0)?
                        .anchor
                } else {
                    position
                };
                self.q(48, if alt { 2 } else { 1 }, 0)?;
                self.q(22, 0, 0)?;
                let main = self.q(4, 0, 0)?;
                self.q(26, main, 0)?;
                self.send(
                    66,
                    0,
                    0,
                    Range {
                        caret: position,
                        anchor,
                    },
                )?;
                self.q(67, 0, 0)?;
            }
        }
        self.finish_x(point)?;
        self.q(70, 0, 0)?;
        Ok(())
    }
    fn up(&self, point: Point, time: u32, modifiers: i32) -> Result<(), ()> {
        let virtual_space = self.q(2, 0, 0)? & if self.q(44, 0, 0)? != 0 { 1 } else { 2 } != 0;
        let mut position = self.location(point, if virtual_space { 4 } else { 0 })?;
        if self.q(71, 0, 0)? != -1 {
            self.q(72, position.position, position.position + 1)?;
        }
        let main = self.q(4, 0, 0)?;
        position = self.outside(position, main - position.position)?;
        if self.q(60, 0, 0)? == 1 {
            self.q(6, 0, 0)?;
            self.send(90, 0, 0, single(position))?;
            self.q(22, 0, 0)?;
            let main = self.q(4, 0, 0)?;
            self.q(26, main, 0)?;
        }
        if self.q(73, 0, 0)? != -1 && self.point(52, 0, point)? != 0 {
            self.q(54, -1, 0)?;
            let character = self.location(point, 2)?;
            let character = self.outside(character, -1)?;
            self.q(74, character.position, (modifiers & 2) as isize)?;
        }
        if self.q(75, 0, 0)? != 0 {
            if self.point(16, 0, point)? != 0 {
                let cursor = self.point(76, 0, point)?;
                self.q(77, cursor, 0)?;
            } else {
                self.q(77, 1, 0)?;
                self.q(78, 0, 0)?;
            }
            self.point(1, 0, point)?;
            self.q(19, 0, 0)?;
            self.q(79, position.position, modifiers as isize)?;
            if self.q(60, 0, 0)? == 2 {
                let rect = self.q(80, 0, 0)?;
                self.send(81, isize::from(modifiers & 2 == 0), rect, single(position))?;
                self.q(82, 0, 0)?;
                self.q(22, 0, 0)?;
            } else {
                if self.q(21, 0, 0)? == 0 {
                    if self.q(45, 0, 0)? > 1 {
                        let count = self.q(45, 0, 0)?;
                        let anchor = self.range(59, count - 1)?.anchor;
                        self.send(
                            83,
                            0,
                            0,
                            Range {
                                caret: position,
                                anchor,
                            },
                        )?;
                        self.q(46, 0, 0)?;
                    } else {
                        let anchor = self.range(65, 0)?.anchor;
                        self.send(
                            57,
                            0,
                            0,
                            Range {
                                caret: position,
                                anchor,
                            },
                        )?;
                    }
                }
                self.q(84, 0, 0)?;
            }
            self.q(67, 0, 0)?;
            self.q(14, time as isize, 0)?;
            self.point(15, 0, point)?;
            self.finish_x(point)?;
            if self.q(87, 0, 0)? == 1 {
                self.q(85, 0, 0)?;
            }
            self.q(6, 0, 0)?;
            self.q(86, 0, 0)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_mouse_policy(
    context: *mut c_void,
    kind: u32,
    time: u32,
    modifiers: i32,
    point: *const Point,
    callback: Callback,
) {
    let point = unsafe { point.as_ref() }.copied().unwrap_or_default();
    let editor = Editor { context, callback };
    let _ = match kind {
        0 => editor.down(point, time, modifiers),
        1 => editor.up(point, time, modifiers),
        2 => editor.point(88, modifiers as isize, point).map(|_| ()),
        _ => Err(()),
    };
}
