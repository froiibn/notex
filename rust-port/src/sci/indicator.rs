// Rust port of Scintilla's Indicator.h and Indicator.cxx: the style of indicators, which
// are text decorations such as underlining.
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Difference from the original: the loops that step along the indicator stop when the
// step is not positive. The original never ends them: `Dots` with a stroke width below
// 0.5 (which `SCI_INDICSETSTROKEWIDTH` accepts), `DotBox` on a box one pixel wide or
// tall, and the other patterns only for negative stroke widths. Every terminating case
// draws exactly what the original draws.

use super::geometry::{
    pixel_align, pixel_align_outside, pixel_align_rectangle, trunc_i32, ColourRGBA, ColourStop, FillStroke, PRectangle, Point, Stroke, XYPosition, BLACK,
};
use super::scintilla_types::{flag_set, indic_value, IndicFlag, IndicatorStyle};
use super::surface::{GradientOptions, Surface};
use super::xpm::RgbaImage;

/// An indicator style and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyleAndColour {
    pub style: IndicatorStyle,
    pub fore: ColourRGBA,
}

impl Default for StyleAndColour {
    fn default() -> Self {
        Self { style: IndicatorStyle::Plain, fore: BLACK }
    }
}

impl StyleAndColour {
    pub const fn new(style: IndicatorStyle, fore: ColourRGBA) -> Self {
        Self { style, fore }
    }
}

/// `strokeWidthScale`: stroke widths are set in hundredths of a pixel.
pub const STROKE_WIDTH_SCALE: i32 = 100;
/// `strokeWidthMax`.
pub const STROKE_WIDTH_MAX: i32 = 10 * STROKE_WIDTH_SCALE;

/// `Indicator::State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorState {
    Normal,
    Hover,
}

/// How one indicator number is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Indicator {
    pub sac_normal: StyleAndColour,
    pub sac_hover: StyleAndColour,
    pub under: bool,
    pub fill_alpha: i32,
    pub outline_alpha: i32,
    pub attributes: IndicFlag,
    pub stroke_width: XYPosition,
}

impl Default for Indicator {
    fn default() -> Self {
        Self {
            sac_normal: StyleAndColour::default(),
            sac_hover: StyleAndColour::default(),
            under: false,
            fill_alpha: 30,
            outline_alpha: 50,
            attributes: IndicFlag::None,
            stroke_width: 1.0,
        }
    }
}

/// Repeats `body` while `more` holds, advancing by `step` that `body` returns; stops when
/// the step would not move forward.
fn step_while(mut x: XYPosition, more: impl Fn(XYPosition) -> bool, mut body: impl FnMut(XYPosition) -> XYPosition) {
    while more(x) {
        let next = body(x);
        if next <= x || next.is_nan() {
            break;
        }
        x = next;
    }
}

impl Indicator {
    pub fn new(style: IndicatorStyle, fore: ColourRGBA, under: bool, fill_alpha: i32, outline_alpha: i32) -> Self {
        Self {
            sac_normal: StyleAndColour::new(style, fore),
            sac_hover: StyleAndColour::new(style, fore),
            under,
            fill_alpha,
            outline_alpha,
            attributes: IndicFlag::None,
            stroke_width: 1.0,
        }
    }

    /// `Indicator(style, fore)` with the default alphas.
    pub fn with_style(style: IndicatorStyle, fore: ColourRGBA) -> Self {
        Self::new(style, fore, false, 30, 50)
    }

    pub fn is_dynamic(&self) -> bool {
        self.sac_normal != self.sac_hover
    }

    pub fn overrides_text_fore(&self) -> bool {
        self.sac_normal.style == IndicatorStyle::TextFore
            || self.sac_hover.style == IndicatorStyle::TextFore
            || self.sac_normal.style == IndicatorStyle::ExplorerLink
            || self.sac_hover.style == IndicatorStyle::ExplorerLink
    }

    pub fn flags(&self) -> IndicFlag {
        self.attributes
    }

    pub fn set_style(&mut self, style: IndicatorStyle) -> bool {
        let different = (self.sac_normal.style != style) || (self.sac_hover.style != style);
        self.sac_normal.style = style;
        self.sac_hover.style = style;
        different
    }

    pub fn set_fore(&mut self, fore: ColourRGBA) -> bool {
        let different = (self.sac_normal.fore != fore) || (self.sac_hover.fore != fore);
        self.sac_normal.fore = fore;
        self.sac_hover.fore = fore;
        different
    }

    fn alpha_of(fore: ColourRGBA, alpha: i32) -> ColourRGBA {
        ColourRGBA::with_alpha(fore, alpha as u32)
    }

    pub fn draw(&self, surface: &mut dyn Surface, rc: PRectangle, rc_line: PRectangle, rc_character: PRectangle, state: IndicatorState, value: i32) {
        let mut sac_draw = self.sac_normal;
        if flag_set(self.flags().0, IndicFlag::ValueFore.0) {
            sac_draw.fore = ColourRGBA::from_rgb(value & indic_value::MASK);
        }
        if state == IndicatorState::Hover {
            sac_draw = self.sac_hover;
        }
        let fore = sac_draw.fore;
        let stroke_width = self.stroke_width;

        let pixel_divisions = surface.pixel_divisions();

        let half_width = stroke_width / 2.0;

        let rc_aligned = pixel_align_outside(rc, pixel_divisions);
        let mut rc_full_height_aligned = pixel_align_outside(rc_line, pixel_divisions);
        rc_full_height_aligned.left = rc_aligned.left;
        rc_full_height_aligned.right = rc_aligned.right;

        let ymid = pixel_align(rc.centre().y, pixel_divisions);

        // This is a reasonable clip for indicators beneath text like underlines
        let mut rc_clip = rc_aligned;
        rc_clip.bottom = rc_full_height_aligned.bottom;

        match sac_draw.style {
            IndicatorStyle::Squiggle => {
                surface.set_clip(rc_clip);
                let top = rc_aligned.top + half_width;
                let x_last = rc_aligned.right + half_width;
                let mut y = 0.0;
                let pitch = 1.0 + stroke_width;
                let mut pts = vec![Point::new(rc_aligned.left + half_width, top + y)];
                step_while(
                    rc_aligned.left + half_width,
                    |x| x < x_last,
                    |x| {
                        let x = x + pitch;
                        y = pitch - y;
                        pts.push(Point::new(x, top + y));
                        x
                    },
                );
                surface.poly_line(&pts, Stroke::new(fore, stroke_width));
                surface.pop_clip();
            }

            IndicatorStyle::SquigglePixmap => {
                let rc_squiggle = pixel_align_rectangle(rc, 1);

                let width = 4000.min(trunc_i32(rc_squiggle.width()));
                let mut image = RgbaImage::new(width, 3, 1.0, None);
                const ALPHA_FULL: u32 = 0xff;
                const ALPHA_SIDE: u32 = 0x2f;
                const ALPHA_SIDE2: u32 = 0x5f;
                for x in 0..width {
                    if x % 2 != 0 {
                        // Two halfway columns have a full pixel in middle flanked by light pixels
                        image.set_pixel(x, 0, ColourRGBA::with_alpha(fore, ALPHA_SIDE));
                        image.set_pixel(x, 1, ColourRGBA::with_alpha(fore, ALPHA_FULL));
                        image.set_pixel(x, 2, ColourRGBA::with_alpha(fore, ALPHA_SIDE));
                    } else {
                        // Extreme columns have a full pixel at bottom or top and a mid-tone pixel in centre
                        image.set_pixel(x, if x % 4 != 0 { 0 } else { 2 }, ColourRGBA::with_alpha(fore, ALPHA_FULL));
                        image.set_pixel(x, 1, ColourRGBA::with_alpha(fore, ALPHA_SIDE2));
                    }
                }
                surface.draw_rgba_image(rc_squiggle, image.get_width(), image.get_height(), image.pixels());
            }

            IndicatorStyle::SquiggleLow => {
                let top = rc_aligned.top + half_width;
                let mut y = 0;
                let x = rc_aligned.left.round() + half_width;
                let mut pts = vec![Point::new(x, top + f64::from(y))];
                let pitch = 2.0 + stroke_width;
                step_while(
                    x + pitch,
                    |x| x < rc_aligned.right,
                    |x| {
                        pts.push(Point::new(x - 1.0, top + f64::from(y)));
                        y = 1 - y;
                        pts.push(Point::new(x, top + f64::from(y)));
                        x + pitch
                    },
                );
                pts.push(Point::new(rc_aligned.right, top + f64::from(y)));
                surface.poly_line(&pts, Stroke::new(fore, stroke_width));
            }

            IndicatorStyle::TT => {
                surface.set_clip(rc_clip);
                let y_line = ymid;
                let pitch = 4.0 + stroke_width;
                step_while(
                    rc_aligned.left + 5.0,
                    |x| x < rc.right + pitch,
                    |x| {
                        let line = PRectangle::new(x - pitch, y_line, x, y_line + stroke_width);
                        surface.fill_rectangle(line, fore.into());
                        let tail = PRectangle::new(x - 2.0 - stroke_width, y_line + stroke_width, x - 2.0, y_line + stroke_width * 2.0);
                        surface.fill_rectangle(tail, fore.into());
                        (x + 1.0) + pitch
                    },
                );
                surface.pop_clip();
            }

            IndicatorStyle::Diagonal => {
                surface.set_clip(rc_clip);
                let top = rc_aligned.top + half_width;
                let pitch = 3.0 + stroke_width;
                step_while(
                    rc_aligned.left + half_width,
                    |x| x < rc.right,
                    |x| {
                        let end_x = x + 3.0;
                        let end_y = top - 1.0;
                        surface.line_draw(Point::new(x, top + 2.0), Point::new(end_x, end_y), Stroke::new(fore, stroke_width));
                        x + pitch
                    },
                );
                surface.pop_clip();
            }

            IndicatorStyle::Strike => {
                let y_strike = rc_line.centre().y.round();
                let rc_strike = PRectangle::new(rc_aligned.left, y_strike, rc_aligned.right, y_strike + stroke_width);
                surface.fill_rectangle(rc_strike, fore.into());
            }

            IndicatorStyle::Hidden | IndicatorStyle::TextFore => {
                // Draw nothing
            }

            IndicatorStyle::Box => {
                let mut rc_box = rc_full_height_aligned;
                rc_box.top += 1.0;
                rc_box.bottom = ymid + 1.0;
                surface.rectangle_frame(rc_box, Stroke::new(Self::alpha_of(fore, self.outline_alpha), stroke_width));
            }

            IndicatorStyle::RoundBox | IndicatorStyle::StraightBox | IndicatorStyle::FullBox => {
                let mut rc_box = rc_full_height_aligned;
                if sac_draw.style != IndicatorStyle::FullBox {
                    rc_box.top += 1.0;
                }
                surface.alpha_rectangle(
                    rc_box,
                    if sac_draw.style == IndicatorStyle::RoundBox { 1.0 } else { 0.0 },
                    FillStroke::new(Self::alpha_of(fore, self.fill_alpha), Self::alpha_of(fore, self.outline_alpha), stroke_width),
                );
            }

            IndicatorStyle::Gradient | IndicatorStyle::GradientCentre => {
                let mut rc_box = rc_full_height_aligned;
                rc_box.top += 1.0;
                let start = Self::alpha_of(fore, self.fill_alpha);
                let end = ColourRGBA::with_alpha(fore, 0);
                let stops = if sac_draw.style == IndicatorStyle::Gradient {
                    vec![ColourStop::new(0.0, start), ColourStop::new(1.0, end)]
                } else {
                    vec![ColourStop::new(0.0, end), ColourStop::new(0.5, start), ColourStop::new(1.0, end)]
                };
                surface.gradient_rectangle(rc_box, &stops, GradientOptions::TopToBottom);
            }

            IndicatorStyle::DotBox => {
                let mut rc_box = rc_full_height_aligned;
                rc_box.top += 1.0;
                // Cap width at 4000 to avoid large allocations when mistakes made
                let width = trunc_i32(rc_box.width()).min(4000);
                let height = trunc_i32(rc_box.height());
                let mut image = RgbaImage::new(width, height, 1.0, None);
                let dot = |x: i32, y: i32| if (x + y) % 2 != 0 { self.outline_alpha } else { self.fill_alpha };
                // Draw horizontal lines top and bottom
                for x in 0..width {
                    let mut y = 0;
                    while y < height {
                        image.set_pixel(x, y, Self::alpha_of(fore, dot(x, y)));
                        if height - 1 <= 0 {
                            break;
                        }
                        y += height - 1;
                    }
                }
                // Draw vertical lines left and right
                for y in 1..height {
                    let mut x = 0;
                    while x < width {
                        image.set_pixel(x, y, Self::alpha_of(fore, dot(x, y)));
                        if width - 1 <= 0 {
                            break;
                        }
                        x += width - 1;
                    }
                }
                surface.draw_rgba_image(rc_box, image.get_width(), image.get_height(), image.pixels());
            }

            IndicatorStyle::Dash => {
                let width_dash = 3.0 + stroke_width.round();
                step_while(
                    rc.left.floor(),
                    |x| x < rc.right,
                    |x| {
                        let rc_dash = PRectangle::new(x, ymid, x + width_dash, ymid + stroke_width.round());
                        surface.fill_rectangle(rc_dash, fore.into());
                        x + 3.0 + width_dash
                    },
                );
            }

            IndicatorStyle::Dots => {
                let width_dot = stroke_width.round();
                step_while(
                    rc.left.floor(),
                    |x| x < rc.right,
                    |x| {
                        let rc_dot = PRectangle::new(x, ymid, x + width_dot, ymid + width_dot);
                        surface.fill_rectangle(rc_dot, fore.into());
                        x + width_dot * 2.0
                    },
                );
            }

            IndicatorStyle::CompositionThick => {
                let rc_composition = PRectangle::new(rc.left + 1.0, rc_line.bottom - 2.0, rc.right - 1.0, rc_line.bottom);
                surface.fill_rectangle(rc_composition, Self::alpha_of(fore, self.outline_alpha).into());
            }

            IndicatorStyle::CompositionThin => {
                let rc_composition = PRectangle::new(rc.left + 1.0, rc_line.bottom - 2.0, rc.right - 1.0, rc_line.bottom - 1.0);
                surface.fill_rectangle(rc_composition, fore.into());
            }

            IndicatorStyle::Point | IndicatorStyle::PointCharacter => {
                if rc_character.width() >= 0.1 {
                    // 1 pixel onto next line if multiphase
                    let pixel_height = rc.height().floor();
                    let x = if sac_draw.style == IndicatorStyle::Point { rc_character.left } else { (rc_character.right + rc_character.left) / 2.0 };
                    // 0.5 is to hit midpoint of pixels:
                    let ix = x.round() + 0.5;
                    let iy = rc.bottom.ceil() + 0.5;
                    let pts = [
                        Point::new(ix - pixel_height, iy), // Left
                        Point::new(ix + pixel_height, iy), // Right
                        Point::new(ix, iy - pixel_height), // Top
                    ];
                    surface.polygon(&pts, FillStroke::both(fore, 1.0));
                }
            }

            IndicatorStyle::PointTop => {
                if rc_character.width() >= 0.1 {
                    // 1 pixel onto previous line if multiphase
                    let pixel_height = rc.height().floor();
                    let x = rc_character.left;
                    // 0.5 is to hit midpoint of pixels:
                    let ix = x.round() + 0.5;
                    let iy = rc_line.top.floor() - 0.5;
                    let pts = [
                        Point::new(ix - pixel_height, iy), // Left
                        Point::new(ix + pixel_height, iy), // Right
                        Point::new(ix, iy + pixel_height), // Bottom
                    ];
                    surface.polygon(&pts, FillStroke::both(fore, 1.0));
                }
            }

            _ => {
                // Either IndicatorStyle::Plain, IndicatorStyle::ExplorerLink or unknown
                surface.fill_rectangle(PRectangle::new(rc_aligned.left, ymid, rc_aligned.right, ymid + stroke_width.round()), fore.into());
            }
        }
    }
}
