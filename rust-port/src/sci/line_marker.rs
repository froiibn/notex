// Rust port of Scintilla's LineMarker.h and LineMarker.cxx: the look of a line marker in
// the margin.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// `Clone` is the original's copy constructor: images are copied, not shared.

use super::geometry::{
    clamp, cpp_max, cpp_min, lround, pixel_align_floor, pixel_align_point, side, trunc_i32, ColourRGBA, Edge, Fill, FillStroke, PRectangle, Point, Stroke,
    XYPosition, BLACK, MAXIMUM_BYTE, WHITE,
};
use super::scintilla_types::{Alpha, Layer, MarginType, MarkerSymbol};
use super::surface::{Font, Surface};
use super::uni_conversion::utf8_from_utf32_character;
use super::xpm::{RgbaImage, Xpm, XpmError};

/// `DrawLineMarkerFn`: a platform's replacement for the marker drawing.
pub type DrawLineMarkerFn = fn(surface: &mut dyn Surface, rc_whole: PRectangle, font_for_character: Option<&dyn Font>, t_fold: i32, margin_style: MarginType, line_marker: &LineMarker);

/// `LineMarker::FoldPart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldPart {
    Undefined = 0,
    Head = 1,
    Body = 2,
    Tail = 3,
    HeadWithTail = 4,
}

#[derive(Debug, Clone)]
pub struct LineMarker {
    pub mark_type: MarkerSymbol,
    pub fore: ColourRGBA,
    pub back: ColourRGBA,
    /// Red by default.
    pub back_selected: ColourRGBA,
    pub layer: Layer,
    pub alpha: Alpha,
    pub stroke_width: XYPosition,
    pub pxpm: Option<Box<Xpm>>,
    pub image: Option<Box<RgbaImage>>,
    /// Some platforms, notably curses, do not support Scintilla's native marker drawing
    /// and draw markers themselves.
    pub custom_draw: Option<DrawLineMarkerFn>,
}

impl Default for LineMarker {
    fn default() -> Self {
        Self {
            mark_type: MarkerSymbol::Circle,
            fore: BLACK,
            back: WHITE,
            back_selected: ColourRGBA::rgb(MAXIMUM_BYTE, 0, 0),
            layer: Layer::Base,
            alpha: Alpha::NoAlpha,
            stroke_width: 1.0,
            pxpm: None,
            image: None,
            custom_draw: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Expansion {
    Minus,
    Plus,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Square,
    Circle,
}

#[allow(clippy::too_many_arguments, reason = "mirrors the original helper")]
fn draw_symbol(
    surface: &mut dyn Surface,
    shape: Shape,
    expansion: Expansion,
    rc_symbol: PRectangle,
    width_stroke: XYPosition,
    colour_fill: ColourRGBA,
    colour_frame: ColourRGBA,
    colour_frame_right: ColourRGBA,
    colour_expansion: ColourRGBA,
) {
    let fill_stroke = FillStroke::new(colour_fill, colour_frame, width_stroke);
    let rc_symbol_left = side(rc_symbol, Edge::Left, (rc_symbol.width() + width_stroke) / 2.0);
    surface.set_clip(rc_symbol_left);
    if shape == Shape::Square {
        // Hollowed square
        surface.rectangle_draw(rc_symbol, fill_stroke);
    } else {
        surface.ellipse(rc_symbol, fill_stroke);
    }
    surface.pop_clip();

    let fill_stroke_right = FillStroke::new(colour_fill, colour_frame_right, width_stroke);
    let rc_symbol_right = side(rc_symbol, Edge::Right, (rc_symbol.width() - width_stroke) / 2.0);
    surface.set_clip(rc_symbol_right);
    if shape == Shape::Square {
        surface.rectangle_draw(rc_symbol, fill_stroke_right);
    } else {
        surface.ellipse(rc_symbol, fill_stroke_right);
    }
    surface.pop_clip();

    let rc_plus_minus = rc_symbol.inset(width_stroke + 1.0);
    let arm_width = (rc_plus_minus.width() - width_stroke) / 2.0;
    let top = rc_plus_minus.top + arm_width;
    let rc_h = PRectangle::new(rc_plus_minus.left, top, rc_plus_minus.right, top + width_stroke);
    surface.fill_rectangle(rc_h, colour_expansion.into());
    if expansion == Expansion::Plus {
        let left = rc_plus_minus.left + arm_width;
        let rc_v = PRectangle::new(left, rc_plus_minus.top, left + width_stroke, rc_plus_minus.bottom);
        surface.fill_rectangle(rc_v, colour_expansion.into());
    }
}

fn draw_tail(surface: &mut dyn Surface, left_line: XYPosition, right_tail: XYPosition, centre_y: XYPosition, width_symbol_stroke: XYPosition, fill: ColourRGBA) {
    let slope_length = 2.0 + width_symbol_stroke;
    let stroke_top = centre_y + slope_length;
    let half_width = width_symbol_stroke / 2.0;
    let stroke_middle = stroke_top + half_width;
    let lines = [
        // Stick
        Point::new(right_tail, stroke_middle),
        Point::new(left_line + half_width + slope_length, stroke_middle),
        // Slope
        Point::new(left_line + width_symbol_stroke / 2.0, centre_y + half_width),
    ];
    surface.poly_line(&lines, Stroke::new(fill, width_symbol_stroke));
}

impl LineMarker {
    pub fn back_with_alpha(&self) -> ColourRGBA {
        ColourRGBA::with_alpha(self.back, self.alpha.0 as u32)
    }

    /// `SetXPM(const char *textForm)`. On error the marker is unchanged, as when the
    /// original throws.
    pub fn set_xpm_text(&mut self, text_form: &[u8]) -> Result<(), XpmError> {
        self.pxpm = Some(Box::new(Xpm::from_text(text_form)?));
        self.mark_type = MarkerSymbol::Pixmap;
        Ok(())
    }

    /// `SetXPM(const char *const *linesForm)`.
    pub fn set_xpm_lines(&mut self, lines_form: &[&[u8]]) -> Result<(), XpmError> {
        self.pxpm = Some(Box::new(Xpm::from_lines(lines_form)?));
        self.mark_type = MarkerSymbol::Pixmap;
        Ok(())
    }

    /// Uses an image already built, for example by `Xpm::from_raw`.
    pub fn set_xpm(&mut self, xpm: Xpm) {
        self.pxpm = Some(Box::new(xpm));
        self.mark_type = MarkerSymbol::Pixmap;
    }

    pub fn set_rgba_image(&mut self, size_rgba_image: Point, scale: f32, pixels_rgba_image: Option<&[u8]>) {
        self.image = Some(Box::new(RgbaImage::new(trunc_i32(size_rgba_image.x), trunc_i32(size_rgba_image.y), scale, pixels_rgba_image)));
        self.mark_type = MarkerSymbol::RgbaImage;
    }

    pub fn aligned_polygon(&self, surface: &mut dyn Surface, pts: &[Point]) {
        let move_by = self.stroke_width / 2.0;
        let points: Vec<Point> = pts.iter().map(|pt| Point::new(pt.x + move_by, pt.y + move_by)).collect();
        surface.polygon(&points, FillStroke::new(self.back, self.fore, self.stroke_width));
    }

    pub fn draw_folding_mark(&self, surface: &mut dyn Surface, rc_whole: PRectangle, part: FoldPart) {
        // Assume: edges of rcWhole are integers.
        // Code can only really handle integer strokeWidth.

        let mut colour_head = self.back;
        let mut colour_body = self.back;
        let mut colour_tail = self.back;

        match part {
            FoldPart::Head | FoldPart::HeadWithTail => {
                colour_head = self.back_selected;
                colour_tail = self.back_selected;
            }
            FoldPart::Body => {
                colour_head = self.back_selected;
                colour_body = self.back_selected;
            }
            FoldPart::Tail => {
                colour_body = self.back_selected;
                colour_tail = self.back_selected;
            }
            FoldPart::Undefined => {}
        }

        let pixel_divisions = surface.pixel_divisions();

        // Folding symbols should have equal height and width to be either a circle or square.
        // So find the minimum of width and height.
        let min_dimension = cpp_min(rc_whole.width(), rc_whole.height() - 2.0).floor() - 1.0;

        // If strokeWidth would take up too much of area reduce to reasonable width.
        let width_stroke = pixel_align_floor(cpp_min(self.stroke_width, min_dimension / 5.0), pixel_divisions);

        // To centre +/-, odd strokeWidth -> odd symbol width, even -> even
        let divisions = f64::from(pixel_divisions);
        let width_symbol = if (lround(min_dimension * divisions) % 2) == (lround(width_stroke * divisions) % 2) {
            min_dimension
        } else {
            min_dimension - (1.0 / divisions)
        };

        let centre = pixel_align_point(rc_whole.centre(), pixel_divisions);

        // Folder symbols and lines follow some rules to join up, fit the pixel grid,
        // and avoid over-painting.

        let half_symbol = (width_symbol / 2.0).round();
        let top_left = Point::new(centre.x - half_symbol, centre.y - half_symbol);
        let rc_symbol = PRectangle::new(top_left.x, top_left.y, top_left.x + width_symbol, top_left.y + width_symbol);
        let left_line = rc_symbol.centre().x - width_stroke / 2.0;
        let right_line = left_line + width_stroke;

        // This is the vertical line through the whole area which is subdivided
        // when there is a symbol on the line or the colour changes for highlighting.
        let rc_v_line = PRectangle::new(left_line, rc_whole.top, right_line, rc_whole.bottom);

        // Portions of rcVLine above and below the symbol.
        let rc_above_symbol = clamp(rc_v_line, Edge::Bottom, rc_symbol.top);
        let rc_below_symbol = clamp(rc_v_line, Edge::Top, rc_symbol.bottom);

        // Projection to right.
        let rc_stick = PRectangle::new(rc_v_line.right, centre.y + 1.0 - width_stroke, rc_whole.right - 1.0, centre.y + 1.0);

        let fill = |colour: ColourRGBA| -> Fill { colour.into() };
        let fore = self.fore;

        match self.mark_type {
            MarkerSymbol::VLine => {
                surface.fill_rectangle(rc_v_line, fill(colour_body));
            }

            MarkerSymbol::LCorner => {
                surface.fill_rectangle(clamp(rc_v_line, Edge::Bottom, centre.y + 1.0), fill(colour_tail));
                surface.fill_rectangle(rc_stick, fill(colour_tail));
            }

            MarkerSymbol::TCorner => {
                surface.fill_rectangle(clamp(rc_v_line, Edge::Bottom, centre.y + 1.0), fill(colour_body));
                surface.fill_rectangle(clamp(rc_v_line, Edge::Top, centre.y + 1.0), fill(colour_head));
                surface.fill_rectangle(rc_stick, fill(colour_tail));
            }

            // CORNERCURVE cases divide slightly lower than CORNER to accommodate the curve
            MarkerSymbol::LCornerCurve => {
                surface.fill_rectangle(clamp(rc_v_line, Edge::Bottom, centre.y), fill(colour_tail));
                draw_tail(surface, left_line, rc_whole.right - 1.0, centre.y - width_stroke, width_stroke, colour_tail);
            }

            MarkerSymbol::TCornerCurve => {
                surface.fill_rectangle(clamp(rc_v_line, Edge::Bottom, centre.y), fill(colour_body));
                surface.fill_rectangle(clamp(rc_v_line, Edge::Top, centre.y), fill(colour_head));
                draw_tail(surface, left_line, rc_whole.right - 1.0, centre.y - width_stroke, width_stroke, colour_tail);
            }

            MarkerSymbol::BoxPlus => {
                draw_symbol(surface, Shape::Square, Expansion::Plus, rc_symbol, width_stroke, fore, colour_head, colour_head, colour_tail);
            }

            MarkerSymbol::BoxPlusConnected => {
                let colour_below = if part == FoldPart::HeadWithTail { colour_tail } else { colour_body };
                surface.fill_rectangle(rc_below_symbol, fill(colour_below));
                surface.fill_rectangle(rc_above_symbol, fill(colour_body));

                let colour_right = if part == FoldPart::Body { colour_tail } else { colour_head };
                draw_symbol(surface, Shape::Square, Expansion::Plus, rc_symbol, width_stroke, fore, colour_head, colour_right, colour_tail);
            }

            MarkerSymbol::BoxMinus => {
                surface.fill_rectangle(rc_below_symbol, fill(colour_head));
                draw_symbol(surface, Shape::Square, Expansion::Minus, rc_symbol, width_stroke, fore, colour_head, colour_head, colour_tail);
            }

            MarkerSymbol::BoxMinusConnected => {
                surface.fill_rectangle(rc_below_symbol, fill(colour_head));
                surface.fill_rectangle(rc_above_symbol, fill(colour_body));

                let colour_right = if part == FoldPart::Body { colour_tail } else { colour_head };
                draw_symbol(surface, Shape::Square, Expansion::Minus, rc_symbol, width_stroke, fore, colour_head, colour_right, colour_tail);
            }

            MarkerSymbol::CirclePlus => {
                draw_symbol(surface, Shape::Circle, Expansion::Plus, rc_symbol, width_stroke, fore, colour_head, colour_head, colour_tail);
            }

            MarkerSymbol::CirclePlusConnected => {
                let colour_below = if part == FoldPart::HeadWithTail { colour_tail } else { colour_body };
                surface.fill_rectangle(rc_below_symbol, fill(colour_below));
                surface.fill_rectangle(rc_above_symbol, fill(colour_body));

                let colour_right = if part == FoldPart::Body { colour_tail } else { colour_head };
                draw_symbol(surface, Shape::Circle, Expansion::Plus, rc_symbol, width_stroke, fore, colour_head, colour_right, colour_tail);
            }

            MarkerSymbol::CircleMinus => {
                surface.fill_rectangle(rc_below_symbol, fill(colour_head));
                draw_symbol(surface, Shape::Circle, Expansion::Minus, rc_symbol, width_stroke, fore, colour_head, colour_head, colour_tail);
            }

            MarkerSymbol::CircleMinusConnected => {
                surface.fill_rectangle(rc_below_symbol, fill(colour_head));
                surface.fill_rectangle(rc_above_symbol, fill(colour_body));
                let colour_right = if part == FoldPart::Body { colour_tail } else { colour_head };
                draw_symbol(surface, Shape::Circle, Expansion::Minus, rc_symbol, width_stroke, fore, colour_head, colour_right, colour_tail);
            }

            _ => {}
        }
    }

    pub fn draw(&self, surface: &mut dyn Surface, rc_whole: PRectangle, font_for_character: Option<&dyn Font>, part: FoldPart, margin_style: MarginType) {
        // This is to satisfy the changed API - eventually the stroke width will be exposed to clients

        if let Some(custom_draw) = self.custom_draw {
            custom_draw(surface, rc_whole, font_for_character, part as i32, margin_style, self);
            return;
        }

        if self.mark_type == MarkerSymbol::Pixmap
            && let Some(pxpm) = &self.pxpm
        {
            pxpm.draw(surface, rc_whole);
            return;
        }
        if self.mark_type == MarkerSymbol::RgbaImage
            && let Some(image) = &self.image
        {
            // Make rectangle just large enough to fit image centred on centre of rcWhole
            let scaled_height = f64::from(image.get_scaled_height());
            let scaled_width = f64::from(image.get_scaled_width());
            let mut rc_image = PRectangle::default();
            rc_image.top = ((rc_whole.top + rc_whole.bottom) - scaled_height) / 2.0;
            rc_image.bottom = rc_image.top + scaled_height;
            rc_image.left = ((rc_whole.left + rc_whole.right) - scaled_width) / 2.0;
            rc_image.right = rc_image.left + scaled_width;
            surface.draw_rgba_image(rc_image, image.get_width(), image.get_height(), image.pixels());
            return;
        }

        if self.mark_type >= MarkerSymbol::VLine && self.mark_type <= MarkerSymbol::CircleMinusConnected {
            self.draw_folding_mark(surface, rc_whole, part);
            return;
        }

        let fore = self.fore;
        let back = self.back;
        let stroke_width = self.stroke_width;

        // Restrict most shapes a bit
        let rc = PRectangle::new(rc_whole.left, rc_whole.top + 1.0, rc_whole.right, rc_whole.bottom - 1.0);
        // Ensure does not go beyond edge
        let min_dim = cpp_min(rc_whole.width(), rc_whole.height() - 2.0) - 1.0;

        let centre = rc_whole.centre();
        let mut centre_x = centre.x.floor();
        let centre_y = centre.y.floor();
        let dim_on2 = (min_dim / 2.0).floor();
        let dim_on4 = (min_dim / 4.0).floor();
        // Half-thickness of the plus/minus bars, historically 1 pixel.  Scale
        // with strokeWidth so the symbols keep their weight when the surface
        // is in device pixels and strokeWidth has been set to match.
        let bar_on2 = cpp_max(stroke_width, 1.0).round();
        let arm_size = dim_on2 - 2.0 * bar_on2;
        if margin_style == MarginType::Number || margin_style == MarginType::Text || margin_style == MarginType::RText {
            // On textual margins move marker to the left to try to avoid overlapping the text
            centre_x = rc_whole.left + dim_on2 + 1.0;
        }

        match self.mark_type {
            MarkerSymbol::RoundRect => {
                let mut rc_rounded = rc;
                rc_rounded.left = rc.left + 1.0;
                rc_rounded.right = rc.right - 1.0;
                surface.rounded_rectangle(rc_rounded, FillStroke::new(back, fore, stroke_width));
            }

            MarkerSymbol::Circle => {
                let rc_circle = PRectangle::new(centre_x - dim_on2, centre_y - dim_on2, centre_x + dim_on2, centre_y + dim_on2);
                surface.ellipse(rc_circle, FillStroke::new(back, fore, stroke_width));
            }

            MarkerSymbol::Arrow => {
                let pts = [
                    Point::new(centre_x - dim_on4, centre_y - dim_on2),
                    Point::new(centre_x - dim_on4, centre_y + dim_on2),
                    Point::new(centre_x + dim_on2 - dim_on4, centre_y),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::ArrowDown => {
                let pts = [
                    Point::new(centre_x - dim_on2, centre_y - dim_on4),
                    Point::new(centre_x + dim_on2, centre_y - dim_on4),
                    Point::new(centre_x, centre_y + dim_on2 - dim_on4),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::Plus => {
                let pts = [
                    Point::new(centre_x - arm_size, centre_y - bar_on2),
                    Point::new(centre_x - bar_on2, centre_y - bar_on2),
                    Point::new(centre_x - bar_on2, centre_y - arm_size),
                    Point::new(centre_x + bar_on2, centre_y - arm_size),
                    Point::new(centre_x + bar_on2, centre_y - bar_on2),
                    Point::new(centre_x + arm_size, centre_y - bar_on2),
                    Point::new(centre_x + arm_size, centre_y + bar_on2),
                    Point::new(centre_x + bar_on2, centre_y + bar_on2),
                    Point::new(centre_x + bar_on2, centre_y + arm_size),
                    Point::new(centre_x - bar_on2, centre_y + arm_size),
                    Point::new(centre_x - bar_on2, centre_y + bar_on2),
                    Point::new(centre_x - arm_size, centre_y + bar_on2),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::Minus => {
                let pts = [
                    Point::new(centre_x - arm_size, centre_y - bar_on2),
                    Point::new(centre_x + arm_size, centre_y - bar_on2),
                    Point::new(centre_x + arm_size, centre_y + bar_on2),
                    Point::new(centre_x - arm_size, centre_y + bar_on2),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::SmallRect => {
                let rc_small = PRectangle::new(rc.left + 1.0, rc.top + 2.0, rc.right - 1.0, rc.bottom - 2.0);
                surface.rectangle_draw(rc_small, FillStroke::new(back, fore, stroke_width));
            }

            MarkerSymbol::Empty | MarkerSymbol::Background | MarkerSymbol::Underline | MarkerSymbol::Available => {
                // An invisible marker so don't draw anything
            }

            MarkerSymbol::DotDotDot => {
                // 3 2x2 dots with 3 pixels between, margin must be 12 wide to show all
                const PITCH_DOTS: XYPosition = 5.0;
                let mut x_blob = (centre_x - (PITCH_DOTS + 1.0)).floor();
                for _ in 0..3 {
                    let rc_blob = PRectangle::new(x_blob, rc.bottom - 4.0, x_blob + 2.0, rc.bottom - 2.0);
                    surface.fill_rectangle(rc_blob, fore.into());
                    x_blob += PITCH_DOTS;
                }
            }

            MarkerSymbol::Arrows => {
                let mut right = centre_x - 4.0 + stroke_width / 2.0;
                let mid_y = centre_y + stroke_width / 2.0;
                let arm_length = (dim_on2 - stroke_width).round();
                for _ in 0..3 {
                    let pts = [Point::new(right - arm_length, mid_y - arm_length), Point::new(right, mid_y), Point::new(right - arm_length, mid_y + arm_length)];
                    surface.poly_line(&pts, Stroke::new(fore, stroke_width));
                    right += stroke_width + 3.0;
                }
            }

            MarkerSymbol::ShortArrow => {
                let pts = [
                    Point::new(centre_x, centre_y + dim_on2),
                    Point::new(centre_x + dim_on2, centre_y),
                    Point::new(centre_x, centre_y - dim_on2),
                    Point::new(centre_x, centre_y - dim_on4),
                    Point::new(centre_x - dim_on4, centre_y - dim_on4),
                    Point::new(centre_x - dim_on4, centre_y + dim_on4),
                    Point::new(centre_x, centre_y + dim_on4),
                    Point::new(centre_x, centre_y + dim_on2),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::FullRect => {
                surface.fill_rectangle(rc_whole, back.into());
            }

            MarkerSymbol::LeftRect => {
                let mut rc_left = rc_whole;
                rc_left.right = rc_left.left + 4.0;
                surface.fill_rectangle(rc_left, back.into());
            }

            MarkerSymbol::Bar => {
                // Hide cap by continuing a bit.
                const CONTINUE_LENGTH: XYPosition = 5.0;
                let mut rc_bar = rc_whole;
                let width_bar = (rc_whole.width() / 3.0).ceil();
                rc_bar.left = centre_x - (width_bar / 2.0).floor();
                rc_bar.right = rc_bar.left + width_bar;
                surface.set_clip(rc_whole); // Hide continued caps
                match part {
                    FoldPart::HeadWithTail => {
                        surface.rectangle_draw(rc_bar, FillStroke::new(back, fore, stroke_width));
                    }
                    FoldPart::Head => {
                        rc_bar.bottom += CONTINUE_LENGTH;
                        surface.rectangle_draw(rc_bar, FillStroke::new(back, fore, stroke_width));
                    }
                    FoldPart::Tail => {
                        rc_bar.top -= CONTINUE_LENGTH;
                        surface.rectangle_draw(rc_bar, FillStroke::new(back, fore, stroke_width));
                    }
                    FoldPart::Body => {
                        rc_bar.top -= CONTINUE_LENGTH;
                        rc_bar.bottom += CONTINUE_LENGTH;
                        surface.rectangle_draw(rc_bar, FillStroke::new(back, fore, stroke_width));
                    }
                    FoldPart::Undefined => {}
                }
                surface.pop_clip();
            }

            MarkerSymbol::Bookmark => {
                let half_height = (min_dim / 3.0).floor();
                let pts = [
                    Point::new(rc_whole.left, centre_y - half_height),
                    Point::new(rc_whole.right - stroke_width - 2.0, centre_y - half_height),
                    Point::new(rc_whole.right - stroke_width - 2.0 - half_height, centre_y),
                    Point::new(rc_whole.right - stroke_width - 2.0, centre_y + half_height),
                    Point::new(rc_whole.left, centre_y + half_height),
                ];
                self.aligned_polygon(surface, &pts);
            }

            MarkerSymbol::VerticalBookmark => {
                let half_width = (min_dim / 3.0).floor();
                let pts = [
                    Point::new(centre_x - half_width, centre_y - dim_on2),
                    Point::new(centre_x + half_width, centre_y - dim_on2),
                    Point::new(centre_x + half_width, centre_y + dim_on2),
                    Point::new(centre_x, centre_y + dim_on2 - half_width),
                    Point::new(centre_x - half_width, centre_y + dim_on2),
                ];
                self.aligned_polygon(surface, &pts);
            }

            _ => {
                if self.mark_type >= MarkerSymbol::Character {
                    let uch = self.mark_type.0 - MarkerSymbol::Character.0;
                    let (bytes, length) = utf8_from_utf32_character(uch);
                    // The original measures the character as a C string.
                    let character = &bytes[..bytes[..length].iter().position(|&byte| byte == 0).unwrap_or(length)];
                    let width = surface.width_text_utf8(font_for_character, character);
                    let mut rc_text = rc;
                    rc_text.left += (rc.width() - width) / 2.0;
                    rc_text.right = rc_text.left + width;
                    surface.draw_text_no_clip_utf8(rc_text, font_for_character, rc_text.bottom - 2.0, character, fore, back);
                } else {
                    // treat as MarkerSymbol::FullRect
                    surface.fill_rectangle(rc_whole, back.into());
                }
            }
        }
    }
}
