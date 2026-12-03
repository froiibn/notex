//! Drag/drop edits, selection hit testing, dwell and mouse capture controllers.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
pub type Callback = unsafe extern "C" fn(
    *mut c_void,
    u32,
    isize,
    isize,
    *mut Range,
    *mut Point,
    *mut isize,
) -> bool;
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
impl Editor {
    fn call(
        &self,
        op: u32,
        a: isize,
        b: isize,
        range: &mut Range,
        point: &mut Point,
    ) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, range, point, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default(), &mut Point::default())
    }
    fn range(&self, op: u32, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(op, index, 0, &mut range, &mut Point::default())?;
        Ok(range)
    }
    fn send(&self, op: u32, a: isize, mut range: Range) -> Result<isize, ()> {
        self.call(op, a, 0, &mut range, &mut Point::default())
    }
    fn position(&self, op: u32, a: isize, position: Position) -> Result<Position, ()> {
        let mut range = single(position);
        self.call(op, a, 0, &mut range, &mut Point::default())?;
        Ok(range.caret)
    }
    fn location(&self, point: Point, flags: isize) -> Result<Position, ()> {
        let mut point = point;
        let mut range = Range::default();
        self.call(30, flags, 0, &mut range, &mut point)?;
        Ok(range.caret)
    }
    fn in_selection(&self, position: isize) -> Result<bool, ()> {
        let main = self.q(13, 0, 0)?;
        let position = self.q(29, position, main - position)?;
        let mut index = 0;
        while index < self.q(7, 0, 0)? {
            let range = self.range(8, index)?;
            if position >= range.caret.position.min(range.anchor.position)
                && position <= range.caret.position.max(range.anchor.position)
            {
                return Ok(true);
            }
            index += 1;
        }
        Ok(false)
    }
    fn point_in_selection(&self, point: Point) -> Result<bool, ()> {
        let position = self.location(point, 2)?;
        let mut range = single(position);
        let mut actual = Point::default();
        self.call(31, 0, 0, &mut range, &mut actual)?;
        let mut index = 0;
        while index < self.q(7, 0, 0)? {
            let range = self.range(8, index)?;
            let first = range.caret.min(range.anchor);
            let last = range.caret.max(range.anchor);
            if position >= first && position <= last {
                let mut hit = true;
                if position == first && point.x < actual.x {
                    hit = false
                }
                if position == last && point.x > actual.x {
                    hit = false
                }
                if hit {
                    return Ok(true);
                }
            }
            index += 1;
        }
        Ok(false)
    }
    fn selection_from_point(&self, point: Point) -> Result<isize, ()> {
        let character = self.location(point, 3)?;
        let mut index = 0;
        while index < self.q(7, 0, 0)? {
            let range = self.range(8, index)?;
            if character >= range.caret.min(range.anchor)
                && character < range.caret.max(range.anchor)
            {
                return Ok(index);
            }
            index += 1;
        }
        let position = self.location(point, 1)?;
        index = 0;
        while index < self.q(7, 0, 0)? {
            let range = self.range(8, index)?;
            if range.caret == range.anchor && position == range.caret {
                return Ok(index);
            }
            index += 1;
        }
        Ok(-1)
    }
    fn drop_at(&self, mut position: Position, moving: bool, rectangular: bool) -> Result<(), ()> {
        if self.q(0, 0, 0)? == 2 {
            self.q(1, 0, 0)?;
        }
        let inside = self.in_selection(position.position)?;
        let edge = position == self.range(3, 0)?.caret || position == self.range(4, 0)?.caret;
        if self.q(0, 0, 0)? != 2 || !inside || edge && !moving {
            let first = self.range(3, 0)?.caret;
            let last = self.range(4, 0)?.caret;
            self.q(5, 0, 0)?;
            let mut after = position;
            if self.q(0, 0, 0)? == 2 && moving {
                if rectangular || self.q(6, 0, 0)? == 3 {
                    let mut index = 0;
                    while index < self.q(7, 0, 0)? {
                        let range = self.range(8, index)?;
                        let start = range.caret.min(range.anchor);
                        if position >= start {
                            let range = self.range(8, index)?;
                            if position > range.caret.max(range.anchor) {
                                let range = self.range(8, index)?;
                                after.position -=
                                    (range.caret.position - range.anchor.position).abs();
                            } else {
                                let range = self.range(8, index)?;
                                after.position -= (position.position
                                    - range.caret.min(range.anchor).position)
                                    .abs();
                            }
                        }
                        index += 1;
                    }
                } else if position > first {
                    after.position -= (last.position - first.position).abs();
                }
                self.q(9, 0, 0)?;
            }
            position = after;
            self.q(10, 0, 0)?;
            if rectangular {
                self.send(11, 0, single(position))?;
                self.send(12, 0, single(position))?;
            } else {
                let main = self.q(13, 0, 0)?;
                position = self.position(14, main - position.position, position)?;
                position = self.position(15, 0, position)?;
                let count = self.q(16, position.position, 0)?;
                if count > 0 {
                    let mut after = position;
                    after.position += count;
                    self.send(
                        17,
                        0,
                        Range {
                            caret: after,
                            anchor: position,
                        },
                    )?;
                }
            }
        } else if self.q(0, 0, 0)? == 2 {
            self.send(12, 0, single(position))?;
        }
        Ok(())
    }
    fn drag_position(&self, mut position: Position) -> Result<(), ()> {
        if position.position >= 0 {
            position = self.position(14, 1, position)?;
            self.send(19, 0, single(position))?;
        }
        let previous = self.range(18, 0)?.caret;
        if previous != position {
            self.send(
                20,
                0,
                Range {
                    caret: position,
                    anchor: previous,
                },
            )?;
            self.q(21, 1, 0)?;
            self.q(22, 0, 0)?;
            if self.q(23, 0, 0)? != 0 && self.q(24, 0, 0)? > 0 && position.position < 0 {
                let period = self.q(24, 0, 0)?;
                let tolerance = self.q(24, 0, 0)? / self.q(28, 0, 0)?;
                self.q(25, period, tolerance)?;
            }
            self.q(26, 0, 0)?;
            self.send(27, 0, single(position))?;
            self.q(26, 0, 0)?;
        }
        Ok(())
    }
    fn dwell(&self, moved: bool) -> Result<(), ()> {
        let delay = if moved {
            self.q(32, 0, 0)?
        } else {
            self.q(33, 0, 0)?
        };
        self.q(34, delay, 0)?;
        if self.q(35, 0, 0)? != 0 && self.q(32, 0, 0)? < self.q(33, 0, 0)? {
            self.q(36, 0, 0)?;
            self.q(37, 0, 0)?;
        }
        self.q(38, 0, 0)?;
        Ok(())
    }
    fn leave(&self) -> Result<(), ()> {
        self.q(39, 0, 0)?;
        self.q(40, -1, 0)?;
        if self.q(41, 0, 0)? == 0 {
            let mut point = Point { x: -1., y: -1. };
            self.call(42, 0, 0, &mut Range::default(), &mut point)?;
            self.dwell(true)?;
        }
        Ok(())
    }
    fn capture(&self, on: bool) -> Result<(), ()> {
        self.q(43, isize::from(on), 0)?;
        if on {
            let period = self.q(44, 0, 0)?;
            let tolerance = self.q(44, 0, 0)? / self.q(28, 0, 0)?;
            self.q(45, period, tolerance)?;
        } else {
            self.q(46, 0, 0)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_pointer_policy(
    context: *mut c_void,
    kind: u32,
    a: isize,
    b: isize,
    range: *const Range,
    point: *const Point,
    callback: Callback,
) -> isize {
    let editor = Editor { context, callback };
    let range = unsafe { range.as_ref() }.copied().unwrap_or_default();
    let point = unsafe { point.as_ref() }.copied().unwrap_or_default();
    match kind {
        0 => editor.drag_position(range.caret).map(|_| 0),
        1 => editor.drop_at(range.caret, a != 0, b != 0).map(|_| 0),
        2 => editor.in_selection(a).map(isize::from),
        3 => editor.point_in_selection(point).map(isize::from),
        4 => editor.selection_from_point(point),
        5 => editor.dwell(a != 0).map(|_| 0),
        6 => editor.leave().map(|_| 0),
        7 => editor.capture(a != 0).map(|_| 0),
        _ => Err(()),
    }
    .unwrap_or(-1)
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_editor_drag_threshold(
    first_x: f64,
    first_y: f64,
    last_x: f64,
    last_y: f64,
) -> bool {
    let dx = first_x - last_x;
    let dy = first_y - last_y;
    dx * dx + dy * dy > 16.
}
