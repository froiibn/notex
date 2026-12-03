// Geometry and pixel data for Scintilla indicator decorations.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const SQUIGGLE: c_int = 1;
const TT: c_int = 2;
const DIAGONAL: c_int = 3;
const STRIKE: c_int = 4;
const HIDDEN: c_int = 5;
const BOX: c_int = 6;
const ROUND_BOX: c_int = 7;
const STRAIGHT_BOX: c_int = 8;
const DASH: c_int = 9;
const DOTS: c_int = 10;
const SQUIGGLE_LOW: c_int = 11;
const DOT_BOX: c_int = 12;
const SQUIGGLE_PIXMAP: c_int = 13;
const COMPOSITION_THICK: c_int = 14;
const COMPOSITION_THIN: c_int = 15;
const FULL_BOX: c_int = 16;
const TEXT_FORE: c_int = 17;
const POINT: c_int = 18;
const POINT_CHARACTER: c_int = 19;
const GRADIENT: c_int = 20;
const GRADIENT_CENTRE: c_int = 21;
const POINT_TOP: c_int = 22;

#[derive(Clone, Copy)]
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

    fn centre_y(self) -> f64 {
        (self.top + self.bottom) / 2.0
    }

    fn align(self, divisions: c_int, outside: bool) -> Self {
        unsafe { notex_geometry_align_rect(self, divisions, outside) }
    }
}

unsafe extern "C" {
    fn notex_geometry_align(value: f64, divisions: c_int) -> f64;
    fn notex_geometry_align_rect(rect: Rect, divisions: c_int, outside: bool) -> Rect;
}

#[repr(C)]
struct Request {
    range: Rect,
    line: Rect,
    character: Rect,
    stroke_width: f64,
    normal_style: c_int,
    normal_colour: u32,
    hover_style: c_int,
    hover_colour: u32,
    value: u32,
    fill_alpha: u32,
    outline_alpha: u32,
    divisions: c_int,
    value_foreground: bool,
    hovered: bool,
}

#[repr(C)]
struct ColourStop {
    position: f64,
    colour: u32,
}

#[repr(C)]
struct Operations {
    set_clip: unsafe extern "C" fn(*mut c_void, &Rect) -> bool,
    pop_clip: unsafe extern "C" fn(*mut c_void) -> bool,
    fill: unsafe extern "C" fn(*mut c_void, &Rect, u32) -> bool,
    frame: unsafe extern "C" fn(*mut c_void, &Rect, u32, f64) -> bool,
    alpha_rect: unsafe extern "C" fn(*mut c_void, &Rect, f64, u32, u32, f64) -> bool,
    line: unsafe extern "C" fn(*mut c_void, &Point, &Point, u32, f64) -> bool,
    path: unsafe extern "C" fn(*mut c_void, *const Point, usize, u32, f64, bool) -> bool,
    image: unsafe extern "C" fn(*mut c_void, &Rect, c_int, c_int, *const u8) -> bool,
    gradient: unsafe extern "C" fn(*mut c_void, &Rect, *const ColourStop, usize) -> bool,
}

fn with_alpha(colour: u32, alpha: u32) -> u32 {
    (colour & 0xff_ffff) | (alpha << 24)
}

struct Painter<'a> {
    context: *mut c_void,
    ops: &'a Operations,
    colour: u32,
    stroke: f64,
}

impl Painter<'_> {
    fn fill(&self, rect: Rect, colour: u32) -> Option<()> {
        unsafe { (self.ops.fill)(self.context, &rect, colour) }.then_some(())
    }

    fn path(&self, points: &[Point], filled: bool) -> Option<()> {
        let width = if filled { 1.0 } else { self.stroke };
        unsafe {
            (self.ops.path)(
                self.context,
                points.as_ptr(),
                points.len(),
                self.colour,
                width,
                filled,
            )
        }
        .then_some(())
    }

    fn clipped(&self, clip: Rect, draw: impl FnOnce() -> Option<()>) -> Option<()> {
        unsafe { (self.ops.set_clip)(self.context, &clip) }.then_some(())?;
        draw()?;
        unsafe { (self.ops.pop_clip)(self.context) }.then_some(())
    }

    fn image(
        &self,
        rect: Rect,
        width: c_int,
        height: c_int,
        paint: impl FnOnce(&mut dyn FnMut(c_int, c_int, u32)),
    ) -> Option<()> {
        let (Ok(cols), Ok(rows)) = (usize::try_from(width), usize::try_from(height)) else {
            return Some(());
        };
        let length = cols.checked_mul(rows)?.checked_mul(4)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(length).ok()?;
        pixels.resize(length, 0);
        paint(&mut |x, y, alpha| {
            let index = 4 * (y as usize * cols + x as usize);
            pixels[index..index + 4].copy_from_slice(&with_alpha(self.colour, alpha).to_le_bytes());
        });
        unsafe { (self.ops.image)(self.context, &rect, width, height, pixels.as_ptr()) }
            .then_some(())
    }

    fn draw(&self, request: &Request, style: c_int) -> Option<()> {
        let rect = request.range;
        let line = request.line;
        let character = request.character;
        let divisions = request.divisions;
        let aligned = rect.align(divisions, true);
        let aligned_line = line.align(divisions, true);
        let full = Rect::new(
            aligned.left,
            aligned_line.top,
            aligned.right,
            aligned_line.bottom,
        );
        let clip = Rect::new(aligned.left, aligned.top, aligned.right, full.bottom);
        let middle = unsafe { notex_geometry_align(rect.centre_y(), divisions) };
        let stroke = self.stroke;
        let half = stroke / 2.0;
        let colour = self.colour;
        let outline = with_alpha(colour, request.outline_alpha);
        let fill = with_alpha(colour, request.fill_alpha);
        match style {
            SQUIGGLE => self.clipped(clip, || {
                let mut x = aligned.left + half;
                let top = aligned.top + half;
                let last = aligned.right + half;
                let pitch = 1.0 + stroke;
                let mut y = 0.0;
                let mut points = vec![Point { x, y: top }];
                while x < last {
                    x += pitch;
                    y = pitch - y;
                    points.push(Point { x, y: top + y });
                }
                self.path(&points, false)
            }),
            SQUIGGLE_PIXMAP => {
                let aligned = rect.align(1, false);
                let width = (aligned.width() as c_int).min(4000);
                self.image(aligned, width, 3, |pixel| {
                    for x in 0..width {
                        if x % 2 != 0 {
                            pixel(x, 0, 0x2f);
                            pixel(x, 1, 0xff);
                            pixel(x, 2, 0x2f);
                        } else {
                            pixel(x, if x % 4 != 0 { 0 } else { 2 }, 0xff);
                            pixel(x, 1, 0x5f);
                        }
                    }
                })
            }
            SQUIGGLE_LOW => {
                let top = aligned.top + half;
                let mut y = 0.0;
                let mut x = aligned.left.round() + half;
                let mut points = vec![Point { x, y: top }];
                let pitch = 2.0 + stroke;
                x += pitch;
                while x < aligned.right {
                    points.push(Point {
                        x: x - 1.0,
                        y: top + y,
                    });
                    y = 1.0 - y;
                    points.push(Point { x, y: top + y });
                    x += pitch;
                }
                points.push(Point {
                    x: aligned.right,
                    y: top + y,
                });
                self.path(&points, false)
            }
            TT => self.clipped(clip, || {
                let mut x = aligned.left + 5.0;
                let pitch = 4.0 + stroke;
                while x < rect.right + pitch {
                    self.fill(Rect::new(x - pitch, middle, x, middle + stroke), colour)?;
                    self.fill(
                        Rect::new(
                            x - 2.0 - stroke,
                            middle + stroke,
                            x - 2.0,
                            middle + stroke * 2.0,
                        ),
                        colour,
                    )?;
                    x += 1.0;
                    x += pitch;
                }
                Some(())
            }),
            DIAGONAL => self.clipped(clip, || {
                let mut x = aligned.left + half;
                let top = aligned.top + half;
                let pitch = 3.0 + stroke;
                while x < rect.right {
                    let start = Point { x, y: top + 2.0 };
                    let end = Point {
                        x: x + 3.0,
                        y: top - 1.0,
                    };
                    unsafe { (self.ops.line)(self.context, &start, &end, colour, stroke) }
                        .then_some(())?;
                    x += pitch;
                }
                Some(())
            }),
            STRIKE => {
                let y = line.centre_y().round();
                self.fill(
                    Rect::new(aligned.left, y, aligned.right, y + stroke),
                    colour,
                )
            }
            HIDDEN | TEXT_FORE => Some(()),
            BOX => {
                let rect = Rect::new(full.left, full.top + 1.0, full.right, middle + 1.0);
                unsafe { (self.ops.frame)(self.context, &rect, outline, stroke) }.then_some(())
            }
            ROUND_BOX | STRAIGHT_BOX | FULL_BOX => {
                let mut rect = full;
                if style != FULL_BOX {
                    rect.top += 1.0;
                }
                let corner = if style == ROUND_BOX { 1.0 } else { 0.0 };
                unsafe { (self.ops.alpha_rect)(self.context, &rect, corner, fill, outline, stroke) }
                    .then_some(())
            }
            GRADIENT | GRADIENT_CENTRE => {
                let rect = Rect::new(full.left, full.top + 1.0, full.right, full.bottom);
                let transparent = with_alpha(colour, 0);
                let bottom = ColourStop {
                    position: 1.0,
                    colour: transparent,
                };
                let gradient = [
                    ColourStop {
                        position: 0.0,
                        colour: fill,
                    },
                    bottom,
                ];
                let centred = [
                    ColourStop {
                        position: 0.0,
                        colour: transparent,
                    },
                    ColourStop {
                        position: 0.5,
                        colour: fill,
                    },
                    ColourStop {
                        position: 1.0,
                        colour: transparent,
                    },
                ];
                let stops = if style == GRADIENT {
                    &gradient[..]
                } else {
                    &centred[..]
                };
                unsafe { (self.ops.gradient)(self.context, &rect, stops.as_ptr(), stops.len()) }
                    .then_some(())
            }
            DOT_BOX => {
                let rect = Rect::new(full.left, full.top + 1.0, full.right, full.bottom);
                let width = (rect.width() as c_int).min(4000);
                let height = rect.height() as c_int;
                self.image(rect, width, height, |pixel| {
                    let mut draw = |x, y| {
                        let alpha = if (x + y) % 2 != 0 {
                            request.outline_alpha
                        } else {
                            request.fill_alpha
                        };
                        pixel(x, y, alpha);
                    };
                    if width > 0 && height > 0 {
                        for x in 0..width {
                            draw(x, 0);
                            if height > 1 {
                                draw(x, height - 1);
                            }
                        }
                        for y in 1..height {
                            draw(0, y);
                            if width > 1 {
                                draw(width - 1, y);
                            }
                        }
                    }
                })
            }
            DASH | DOTS => {
                let rounded = stroke.round();
                let width = if style == DASH {
                    3.0 + rounded
                } else {
                    rounded
                };
                let pitch = if style == DASH {
                    3.0 + width
                } else {
                    width * 2.0
                };
                if pitch <= 0.0 {
                    return Some(());
                }
                let mut x = rect.left.floor();
                while x < rect.right {
                    self.fill(Rect::new(x, middle, x + width, middle + rounded), colour)?;
                    x += pitch;
                }
                Some(())
            }
            COMPOSITION_THICK | COMPOSITION_THIN => {
                let thick = style == COMPOSITION_THICK;
                let bottom = line.bottom - if thick { 0.0 } else { 1.0 };
                self.fill(
                    Rect::new(rect.left + 1.0, line.bottom - 2.0, rect.right - 1.0, bottom),
                    if thick { outline } else { colour },
                )
            }
            POINT | POINT_CHARACTER | POINT_TOP if character.width() >= 0.1 => {
                let height = rect.height().floor();
                let x = if style == POINT_CHARACTER {
                    (character.right + character.left) / 2.0
                } else {
                    character.left
                };
                let x = x.round() + 0.5;
                let (y, tip) = if style == POINT_TOP {
                    let y = line.top.floor() - 0.5;
                    (y, y + height)
                } else {
                    let y = rect.bottom.ceil() + 0.5;
                    (y, y - height)
                };
                self.path(
                    &[
                        Point { x: x - height, y },
                        Point { x: x + height, y },
                        Point { x, y: tip },
                    ],
                    true,
                )
            }
            POINT | POINT_CHARACTER | POINT_TOP => Some(()),
            _ => self.fill(
                Rect::new(aligned.left, middle, aligned.right, middle + stroke.round()),
                colour,
            ),
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_indicator_draw(request: &Request, context: *mut c_void, ops: &Operations) {
    let (style, colour) = if request.hovered {
        (request.hover_style, request.hover_colour)
    } else {
        let colour = if request.value_foreground {
            with_alpha(request.value, 255)
        } else {
            request.normal_colour
        };
        (request.normal_style, colour)
    };
    let painter = Painter {
        context,
        ops,
        colour,
        stroke: request.stroke_width,
    };
    let _ = painter.draw(request, style);
}
