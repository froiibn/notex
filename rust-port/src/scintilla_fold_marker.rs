// Folding glyph geometry for Scintilla's native margin.
// Copyright 1998-2011 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const LEFT: c_int = 0;
const TOP: c_int = 1;
const BOTTOM: c_int = 2;
const RIGHT: c_int = 3;

const HEAD: c_int = 1;
const BODY: c_int = 2;
const TAIL: c_int = 3;
const HEAD_WITH_TAIL: c_int = 4;

const VERTICAL_LINE: c_int = 9;
const L_CORNER: c_int = 10;
const T_CORNER: c_int = 11;
const BOX_PLUS: c_int = 12;
const BOX_PLUS_CONNECTED: c_int = 13;
const BOX_MINUS_CONNECTED: c_int = 15;
const L_CURVE: c_int = 16;
const T_CURVE: c_int = 17;
const CIRCLE_PLUS: c_int = 18;
const CIRCLE_PLUS_CONNECTED: c_int = 19;
const CIRCLE_MINUS_CONNECTED: c_int = 21;

#[repr(C)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    fn width(self) -> f64 {
        self.right - self.left
    }

    fn height(self) -> f64 {
        self.bottom - self.top
    }

    fn centre(self) -> Point {
        Point {
            x: (self.left + self.right) / 2.0,
            y: (self.top + self.bottom) / 2.0,
        }
    }

    fn inset(self, delta: f64) -> Self {
        Self::new(
            self.left + delta,
            self.top + delta,
            self.right - delta,
            self.bottom - delta,
        )
    }

    fn clamp(self, edge: c_int, position: f64) -> Self {
        unsafe { notex_geometry_clamp(self, edge, position) }
    }

    fn side(self, edge: c_int, size: f64) -> Self {
        unsafe { notex_geometry_side(self, edge, size) }
    }
}

unsafe extern "C" {
    fn notex_geometry_clamp(rect: Rect, edge: c_int, position: f64) -> Rect;
    fn notex_geometry_side(rect: Rect, edge: c_int, size: f64) -> Rect;
    fn notex_geometry_align(value: f64, divisions: c_int) -> f64;
    fn notex_geometry_floor(value: f64, divisions: c_int) -> f64;
}

#[repr(C)]
struct Request {
    area: Rect,
    stroke: f64,
    symbol: c_int,
    part: c_int,
    divisions: c_int,
    foreground: u32,
    background: u32,
    selected: u32,
}

#[repr(C)]
struct Operations {
    set_clip: unsafe extern "C" fn(*mut c_void, &Rect) -> bool,
    pop_clip: unsafe extern "C" fn(*mut c_void) -> bool,
    shape: unsafe extern "C" fn(*mut c_void, &Rect, u32, u32, f64, bool) -> bool,
    fill: unsafe extern "C" fn(*mut c_void, &Rect, u32) -> bool,
    tail: unsafe extern "C" fn(*mut c_void, *const Point, u32, f64) -> bool,
}

struct Palette {
    head: u32,
    body: u32,
    tail: u32,
}

impl Palette {
    fn for_part(part: c_int, normal: u32, selected: u32) -> Self {
        match part {
            HEAD | HEAD_WITH_TAIL => Self {
                head: selected,
                body: normal,
                tail: selected,
            },
            BODY => Self {
                head: selected,
                body: selected,
                tail: normal,
            },
            TAIL => Self {
                head: normal,
                body: selected,
                tail: selected,
            },
            _ => Self {
                head: normal,
                body: normal,
                tail: normal,
            },
        }
    }
}

struct Painter<'a> {
    context: *mut c_void,
    ops: &'a Operations,
    stroke: f64,
}

impl Painter<'_> {
    fn fill(&self, rect: Rect, colour: u32) -> Option<()> {
        unsafe { (self.ops.fill)(self.context, &rect, colour) }.then_some(())
    }

    fn tail(&self, left: f64, right: f64, centre: f64, colour: u32) -> Option<()> {
        let slope = 2.0 + self.stroke;
        let top = centre + slope;
        let half = self.stroke / 2.0;
        let middle = top + half;
        let points = [
            Point {
                x: right,
                y: middle,
            },
            Point {
                x: left + half + slope,
                y: middle,
            },
            Point {
                x: left + half,
                y: centre + half,
            },
        ];
        unsafe { (self.ops.tail)(self.context, points.as_ptr(), colour, self.stroke) }.then_some(())
    }

    fn shape(
        &self,
        rect: Rect,
        circle: bool,
        plus: bool,
        fill: u32,
        frames: [u32; 2],
        cross: u32,
    ) -> Option<()> {
        let stroke = self.stroke;
        let clips = [
            rect.side(LEFT, (rect.width() + stroke) / 2.0),
            rect.side(RIGHT, (rect.width() - stroke) / 2.0),
        ];
        for (clip, frame) in clips.into_iter().zip(frames) {
            unsafe { (self.ops.set_clip)(self.context, &clip) }.then_some(())?;
            unsafe { (self.ops.shape)(self.context, &rect, fill, frame, stroke, circle) }
                .then_some(())?;
            unsafe { (self.ops.pop_clip)(self.context) }.then_some(())?;
        }
        let inside = rect.inset(stroke + 1.0);
        let arm = (inside.width() - stroke) / 2.0;
        let top = inside.top + arm;
        self.fill(
            Rect::new(inside.left, top, inside.right, top + stroke),
            cross,
        )?;
        if plus {
            let left = inside.left + arm;
            self.fill(
                Rect::new(left, inside.top, left + stroke, inside.bottom),
                cross,
            )?;
        }
        Some(())
    }

    fn draw(&self, request: &Request, centre: Point, symbol: Rect, colours: Palette) -> Option<()> {
        let area = request.area;
        let part = request.part;
        let width = self.stroke;
        let left_line = symbol.centre().x - width / 2.0;
        let vertical = Rect::new(left_line, area.top, left_line + width, area.bottom);
        let above = vertical.clamp(BOTTOM, symbol.top);
        let below = vertical.clamp(TOP, symbol.bottom);
        let stick = Rect::new(
            vertical.right,
            centre.y + 1.0 - width,
            area.right - 1.0,
            centre.y + 1.0,
        );
        match request.symbol {
            VERTICAL_LINE => self.fill(vertical, colours.body),
            L_CORNER => {
                self.fill(vertical.clamp(BOTTOM, centre.y + 1.0), colours.tail)?;
                self.fill(stick, colours.tail)
            }
            T_CORNER => {
                self.fill(vertical.clamp(BOTTOM, centre.y + 1.0), colours.body)?;
                self.fill(vertical.clamp(TOP, centre.y + 1.0), colours.head)?;
                self.fill(stick, colours.tail)
            }
            L_CURVE | T_CURVE => {
                let colour = if request.symbol == L_CURVE {
                    colours.tail
                } else {
                    colours.body
                };
                self.fill(vertical.clamp(BOTTOM, centre.y), colour)?;
                if request.symbol == T_CURVE {
                    self.fill(vertical.clamp(TOP, centre.y), colours.head)?;
                }
                self.tail(left_line, area.right - 1.0, centre.y - width, colours.tail)
            }
            mark @ (BOX_PLUS..=BOX_MINUS_CONNECTED | CIRCLE_PLUS..=CIRCLE_MINUS_CONNECTED) => {
                let circle = mark >= CIRCLE_PLUS;
                let plus = matches!(
                    mark,
                    BOX_PLUS | BOX_PLUS_CONNECTED | CIRCLE_PLUS | CIRCLE_PLUS_CONNECTED
                );
                let connected = matches!(
                    mark,
                    BOX_PLUS_CONNECTED
                        | BOX_MINUS_CONNECTED
                        | CIRCLE_PLUS_CONNECTED
                        | CIRCLE_MINUS_CONNECTED
                );
                if !plus {
                    self.fill(below, colours.head)?;
                } else if connected {
                    let colour = if part == HEAD_WITH_TAIL {
                        colours.tail
                    } else {
                        colours.body
                    };
                    self.fill(below, colour)?;
                }
                if connected {
                    self.fill(above, colours.body)?;
                }
                let right = if connected && part == BODY {
                    colours.tail
                } else {
                    colours.head
                };
                self.shape(
                    symbol,
                    circle,
                    plus,
                    request.foreground,
                    [colours.head, right],
                    colours.tail,
                )
            }
            _ => Some(()),
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_fold_marker_draw(request: &Request, context: *mut c_void, ops: &Operations) {
    let area = request.area;
    let divisions = request.divisions;
    let min_dimension = area.width().min(area.height() - 2.0).floor() - 1.0;
    let stroke =
        unsafe { notex_geometry_floor(request.stroke.min(min_dimension / 5.0), divisions) };
    let pixels = f64::from(divisions);
    let parity = |width: f64| (width * pixels).round() as c_int % 2;
    let size = if parity(min_dimension) == parity(stroke) {
        min_dimension
    } else {
        min_dimension - 1.0 / pixels
    };
    let area_centre = area.centre();
    let centre = Point {
        x: unsafe { notex_geometry_align(area_centre.x, divisions) },
        y: unsafe { notex_geometry_align(area_centre.y, divisions) },
    };
    let half = (size / 2.0).round();
    let left = centre.x - half;
    let top = centre.y - half;
    let symbol = Rect::new(left, top, left + size, top + size);
    let painter = Painter {
        context,
        ops,
        stroke,
    };
    let colours = Palette::for_part(request.part, request.background, request.selected);
    let _ = painter.draw(request, centre, symbol, colours);
}
