//! Drag selection, throttled autoscroll, dwell scheduling and cursor routing.
use crate::{
    scintilla_editor_mouse::Frame as MouseFrame,
    scintilla_editor_navigation::{Position, Range},
    scintilla_editor_pointer::{Point, notex_editor_drag_threshold},
};
use std::ffi::c_void;
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Rectangle {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Frame {
    pub mouse: MouseFrame,
    pub rectangle: Rectangle,
}
pub type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame) -> bool;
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
    fn call(&self, op: u32, a: isize, b: isize, frame: &mut Frame) -> Result<isize, ()> {
        if unsafe { (self.callback)(self.context, op, a, b, frame) } {
            Ok(frame.mouse.value)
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
                mouse: MouseFrame {
                    point,
                    ..MouseFrame::default()
                },
                ..Frame::default()
            },
        )
    }
    fn get_point(&self, op: u32) -> Result<Point, ()> {
        let mut frame = Frame::default();
        self.call(op, 0, 0, &mut frame)?;
        Ok(frame.mouse.point)
    }
    fn range(&self, op: u32) -> Result<Range, ()> {
        let mut frame = Frame::default();
        self.call(op, 0, 0, &mut frame)?;
        Ok(frame.mouse.range)
    }
    fn send(&self, op: u32, a: isize, b: isize, range: Range) -> Result<isize, ()> {
        self.call(
            op,
            a,
            b,
            &mut Frame {
                mouse: MouseFrame {
                    range,
                    ..MouseFrame::default()
                },
                ..Frame::default()
            },
        )
    }
    fn run(&self, point: Point, modifiers: i32) -> Result<(), ()> {
        let last = self.get_point(0)?;
        if last.x != point.x || last.y != point.y {
            self.q(1, 1, 0)?;
        }
        let options = self.q(2, 0, 0)?;
        let rectangular = self.q(3, 0, 0)? != 0;
        let flags = if options & if rectangular { 1 } else { 2 } != 0 {
            4
        } else {
            0
        };
        let mut frame = Frame {
            mouse: MouseFrame {
                point,
                ..MouseFrame::default()
            },
            ..Frame::default()
        };
        self.call(4, flags, 0, &mut frame)?;
        let position = frame.mouse.range.caret;
        let main = self.q(5, 0, 0)?;
        frame.mouse.range = single(position);
        self.call(6, main - position.position, 0, &mut frame)?;
        let position = frame.mouse.range.caret;
        if self.q(7, 0, 0)? != 0 && self.q(8, 0, 0)? == 1 {
            let last = self.get_point(0)?;
            if notex_editor_drag_threshold(last.x, last.y, point.x, point.y) {
                self.q(10, 0, 0)?;
                self.send(11, 0, 0, single(position))?;
                self.q(12, 0, 0)?;
                self.q(13, 0, 0)?;
            }
            return Ok(());
        }
        self.point(14, 0, point)?;
        let mut frame = Frame::default();
        self.call(15, 0, 0, &mut frame)?;
        let mut rectangle = frame.rectangle;
        let origin = self.get_point(16)?;
        rectangle.top -= origin.y;
        rectangle.bottom -= origin.y;
        if self.q(17, 0, 0)? < self.q(18, 0, 0)?
            && point.x >= rectangle.left
            && point.x <= rectangle.right
            && point.y >= rectangle.top
            && point.y <= rectangle.bottom
        {
            let interval = self.q(17, 0, 0)?;
            let tolerance = self.q(17, 0, 0)? / self.q(19, 0, 0)?;
            self.q(20, interval, tolerance)?;
        }
        if self.q(21, 0, 0)? != 0 {
            let ticks = self.q(22, 0, 0)? - self.q(23, 0, 0)?;
            self.q(24, ticks, 0)?;
            if self.q(22, 0, 0)? > 0 {
                return Ok(());
            }
            let delay = self.q(25, 0, 0)?;
            self.q(24, delay, 0)?;
            if self.range(26)?.caret.position >= 0 {
                self.send(11, 0, 0, single(position))?;
            } else if self.q(27, 0, 0)? == 0 {
                if self.q(28, 0, 0)? == 1 && modifiers & 4 != 0 && self.q(29, 0, 0)? != 0 {
                    self.q(30, 2, 0)?;
                }
                if self.q(3, 0, 0)? != 0 {
                    let anchor = self.range(31)?.anchor;
                    self.send(
                        32,
                        0,
                        0,
                        Range {
                            caret: position,
                            anchor,
                        },
                    )?;
                    let anchor = self.range(33)?.anchor;
                    self.send(
                        34,
                        0,
                        0,
                        Range {
                            caret: position,
                            anchor,
                        },
                    )?;
                } else if self.q(35, 0, 0)? > 1 {
                    let main = self.range(33)?;
                    self.send(36, 0, 0, main)?;
                    let anchor = self.range(33)?.anchor;
                    let range = Range {
                        caret: position,
                        anchor,
                    };
                    self.send(37, 0, 0, range)?;
                    self.send(36, 1, 0, range)?;
                } else {
                    let anchor = self.range(33)?.anchor;
                    self.send(
                        34,
                        0,
                        0,
                        Range {
                            caret: position,
                            anchor,
                        },
                    )?;
                }
            } else if self.q(27, 0, 0)? == 1 {
                if position.position != self.q(38, 0, 0)? {
                    self.q(39, -1, 0)?;
                    self.q(40, position.position, 0)?;
                }
            } else {
                let anchor = self.q(41, 0, 0)?;
                let whole = self.q(27, 0, 0)? == 3;
                let mut frame = Frame {
                    mouse: MouseFrame {
                        value: isize::from(whole),
                        ..MouseFrame::default()
                    },
                    ..Frame::default()
                };
                self.call(42, position.position, anchor, &mut frame)?;
            }
            let display = self.q(43, position.position, 0)?;
            if point.y >= rectangle.bottom {
                let lines = self.q(44, 0, 0)?;
                self.q(45, display - lines + 1, 0)?;
                self.q(46, 0, 0)?;
            } else if point.y < rectangle.top {
                self.q(45, display, 0)?;
                self.q(46, 0, 0)?;
            }
            self.q(47, 0, 0)?;
            if self.q(48, 0, 0)? == 0 && self.point(49, 0, point)? == 0 {
                self.q(50, 0, 0)?;
            }
            if self.q(51, 0, 0)? != -1 {
                let actual = self.point(52, 3, point)?;
                if actual != self.q(51, 0, 0)? {
                    if self.q(8, 0, 0)? == 0 {
                        self.q(53, 0, 0)?;
                    }
                    self.q(54, -1, 0)?;
                }
            }
        } else {
            if self.q(55, 0, 0)? > 0 && self.point(56, 0, point)? != 0 {
                let cursor = self.point(57, 0, point)?;
                self.q(58, cursor, 0)?;
                self.q(50, 0, 0)?;
                self.q(59, -1, 0)?;
                return Ok(());
            }
            if self.q(7, 0, 0)? != 0 && self.point(60, 0, point)? != 0 && self.q(61, 0, 0)? == 0 {
                self.q(62, 0, 0)?;
                self.q(59, -1, 0)?;
            } else {
                self.point(63, 0, point)?;
                if self.point(49, 0, point)? != 0 {
                    self.q(64, 0, 0)?;
                    self.point(65, 0, point)?;
                } else {
                    if self.q(66, 0, 0)? != -1 {
                        self.q(64, 0, 0)?;
                    } else {
                        self.q(53, 0, 0)?;
                    }
                    self.q(50, 0, 0)?;
                }
            }
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_button_move(
    context: *mut c_void,
    modifiers: i32,
    point: *const Point,
    callback: Callback,
) {
    let point = unsafe { point.as_ref() }.copied().unwrap_or_default();
    let editor = Editor { context, callback };
    let _ = editor.run(point, modifiers);
}
