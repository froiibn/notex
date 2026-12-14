// Rust port of Scintilla's Geometry.h and Geometry.cxx: classes and functions for
// geometric and colour calculations.
// Copyright 2020 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The helpers at the end reproduce C++ semantics that differ from Rust's own methods
// and that the view layer depends on: `std::max`/`std::min`/`std::clamp` treat NaN
// by their comparison order rather than by IEEE rules, `std::lround` returns a 32-bit
// `long` on Windows, and an out-of-range double converted to an integer yields the
// x64 "integer indefinite" value instead of saturating as on ARM64.

use std::ops::{Add, Div, Mul, Sub};

/// `XYPOSITION`: a coordinate in pixels.
pub type XYPosition = f64;

/// A geometric point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: XYPosition,
    pub y: XYPosition,
}

impl Point {
    pub const fn new(x: XYPosition, y: XYPosition) -> Self {
        Self { x, y }
    }

    pub const fn from_ints(x: i32, y: i32) -> Self {
        Self { x: x as XYPosition, y: y as XYPosition }
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<XYPosition> for Point {
    type Output = Self;
    fn mul(self, multiplier: XYPosition) -> Self {
        Self::new(self.x * multiplier, self.y * multiplier)
    }
}

/// A horizontal interval.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Interval {
    pub left: XYPosition,
    pub right: XYPosition,
}

impl Interval {
    pub const fn new(left: XYPosition, right: XYPosition) -> Self {
        Self { left, right }
    }

    pub fn width(&self) -> XYPosition {
        self.right - self.left
    }

    pub fn empty(&self) -> bool {
        self.width() <= 0.0
    }

    pub fn intersects(&self, other: Interval) -> bool {
        (self.right > other.left) && (self.left < other.right)
    }

    pub fn offset(&self, offset: XYPosition) -> Interval {
        Interval::new(self.left + offset, self.right + offset)
    }

    pub fn from_left_and_width(left: XYPosition, width: XYPosition) -> Interval {
        Interval::new(left, left + width)
    }
}

/// A rectangle that contains its top and left sides but not its right and bottom sides.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PRectangle {
    pub left: XYPosition,
    pub top: XYPosition,
    pub right: XYPosition,
    pub bottom: XYPosition,
}

impl PRectangle {
    pub const fn new(left: XYPosition, top: XYPosition, right: XYPosition, bottom: XYPosition) -> Self {
        Self { left, top, right, bottom }
    }

    pub const fn from_ints(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self::new(left as XYPosition, top as XYPosition, right as XYPosition, bottom as XYPosition)
    }

    pub fn contains(&self, pt: Point) -> bool {
        (pt.x >= self.left) && (pt.x <= self.right) && (pt.y >= self.top) && (pt.y <= self.bottom)
    }

    /// Does the rectangle contain all of the pixel to left/below the point?
    pub fn contains_whole_pixel(&self, pt: Point) -> bool {
        (pt.x >= self.left) && ((pt.x + 1.0) <= self.right) && (pt.y >= self.top) && ((pt.y + 1.0) <= self.bottom)
    }

    pub fn contains_rectangle(&self, rc: PRectangle) -> bool {
        (rc.left >= self.left) && (rc.right <= self.right) && (rc.top >= self.top) && (rc.bottom <= self.bottom)
    }

    pub fn intersects(&self, other: PRectangle) -> bool {
        (self.right > other.left) && (self.left < other.right) && (self.bottom > other.top) && (self.top < other.bottom)
    }

    pub fn intersects_interval(&self, horizontal_bounds: Interval) -> bool {
        (self.right > horizontal_bounds.left) && (self.left < horizontal_bounds.right)
    }

    pub fn move_by(&mut self, x_delta: XYPosition, y_delta: XYPosition) {
        self.left += x_delta;
        self.top += y_delta;
        self.right += x_delta;
        self.bottom += y_delta;
    }

    pub fn with_horizontal_bounds(&self, horizontal: Interval) -> PRectangle {
        PRectangle::new(horizontal.left, self.top, horizontal.right, self.bottom)
    }

    pub fn inset(&self, delta: XYPosition) -> PRectangle {
        PRectangle::new(self.left + delta, self.top + delta, self.right - delta, self.bottom - delta)
    }

    pub fn inset_point(&self, delta: Point) -> PRectangle {
        PRectangle::new(self.left + delta.x, self.top + delta.y, self.right - delta.x, self.bottom - delta.y)
    }

    pub fn centre(&self) -> Point {
        Point::new((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }

    pub fn width(&self) -> XYPosition {
        self.right - self.left
    }

    pub fn height(&self) -> XYPosition {
        self.bottom - self.top
    }

    pub fn empty(&self) -> bool {
        (self.height() <= 0.0) || (self.width() <= 0.0)
    }
}

impl Mul<XYPosition> for PRectangle {
    type Output = Self;
    fn mul(self, multiplier: XYPosition) -> Self {
        PRectangle::new(self.left * multiplier, self.top * multiplier, self.right * multiplier, self.bottom * multiplier)
    }
}

impl Div<XYPosition> for PRectangle {
    type Output = Self;
    fn div(self, divisor: XYPosition) -> Self {
        PRectangle::new(self.left / divisor, self.top / divisor, self.right / divisor, self.bottom / divisor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Bottom,
    Right,
}

/// Move one side of the rectangle to `position`, kept within the rectangle.
pub fn clamp(rc: PRectangle, edge: Edge, position: XYPosition) -> PRectangle {
    match edge {
        Edge::Left => PRectangle::new(cpp_clamp(position, rc.left, rc.right), rc.top, rc.right, rc.bottom),
        Edge::Top => PRectangle::new(rc.left, cpp_clamp(position, rc.top, rc.bottom), rc.right, rc.bottom),
        Edge::Right => PRectangle::new(rc.left, rc.top, cpp_clamp(position, rc.left, rc.right), rc.bottom),
        Edge::Bottom => PRectangle::new(rc.left, rc.top, rc.right, cpp_clamp(position, rc.top, rc.bottom)),
    }
}

/// The part of the rectangle `size` wide along one side.
pub fn side(rc: PRectangle, edge: Edge, size: XYPosition) -> PRectangle {
    match edge {
        Edge::Left => PRectangle::new(rc.left, rc.top, cpp_min(rc.left + size, rc.right), rc.bottom),
        Edge::Top => PRectangle::new(rc.left, rc.top, rc.right, cpp_min(rc.top + size, rc.bottom)),
        Edge::Right => PRectangle::new(cpp_max(rc.left, rc.right - size), rc.top, rc.right, rc.bottom),
        Edge::Bottom => PRectangle::new(rc.left, cpp_max(rc.top, rc.bottom - size), rc.right, rc.bottom),
    }
}

pub fn intersection(a: Interval, b: Interval) -> Interval {
    let left_max = cpp_max(a.left, b.left);
    let right_min = cpp_min(a.right, b.right);
    // If the result would have a negative width. make empty instead.
    let right_result = if right_min >= left_max { right_min } else { left_max };
    Interval::new(left_max, right_result)
}

pub fn intersection_rectangle(rc: PRectangle, horizontal_bounds: Interval) -> PRectangle {
    let intersection = intersection(horizontal_bounds_of(rc), horizontal_bounds);
    PRectangle::new(intersection.left, rc.top, intersection.right, rc.bottom)
}

/// `HorizontalBounds`.
pub fn horizontal_bounds_of(rc: PRectangle) -> Interval {
    Interval::new(rc.left, rc.right)
}

pub fn pixel_align(xy: XYPosition, pixel_divisions: i32) -> XYPosition {
    let divisions = XYPosition::from(pixel_divisions);
    (xy * divisions).round() / divisions
}

pub fn pixel_align_floor(xy: XYPosition, pixel_divisions: i32) -> XYPosition {
    let divisions = XYPosition::from(pixel_divisions);
    (xy * divisions).floor() / divisions
}

pub fn pixel_align_ceil(xy: XYPosition, pixel_divisions: i32) -> XYPosition {
    let divisions = XYPosition::from(pixel_divisions);
    (xy * divisions).ceil() / divisions
}

pub fn pixel_align_point(pt: Point, pixel_divisions: i32) -> Point {
    Point::new(pixel_align(pt.x, pixel_divisions), pixel_align(pt.y, pixel_divisions))
}

/// Move left and right side to nearest pixel to avoid blurry visuals.
/// The top and bottom should be integers but floor them to make sure.
/// `pixel_divisions` is commonly 1 except for 'retina' displays where it is 2.
pub fn pixel_align_rectangle(rc: PRectangle, pixel_divisions: i32) -> PRectangle {
    PRectangle::new(
        pixel_align(rc.left, pixel_divisions),
        pixel_align_floor(rc.top, pixel_divisions),
        pixel_align(rc.right, pixel_divisions),
        pixel_align_floor(rc.bottom, pixel_divisions),
    )
}

/// Move left and right side to extremes (floor(left) ceil(right)) to avoid blurry visuals.
pub fn pixel_align_outside(rc: PRectangle, pixel_divisions: i32) -> PRectangle {
    PRectangle::new(
        pixel_align_floor(rc.left, pixel_divisions),
        pixel_align_floor(rc.top, pixel_divisions),
        pixel_align_ceil(rc.right, pixel_divisions),
        pixel_align_floor(rc.bottom, pixel_divisions),
    )
}

/// `componentMaximum`.
pub const COMPONENT_MAXIMUM: f32 = 255.0;
/// `maximumByte`.
pub const MAXIMUM_BYTE: u32 = 0xff;

/// An RGBA colour with 8 bits for each component: red in the low byte, alpha in the
/// high byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct ColourRGBA(i32);

impl ColourRGBA {
    const RGB_MASK: i32 = 0xff_ffff;
    const G_SHIFT: u32 = 8;
    const B_SHIFT: u32 = 16;
    const A_SHIFT: u32 = 24;

    /// The colour with this integer representation.
    pub const fn new(co: i32) -> Self {
        Self(co)
    }

    /// From components; as in the original, bits beyond each component's byte spill into
    /// the next component and the alpha bits beyond 32 are lost.
    pub const fn from_components(red: u32, green: u32, blue: u32, alpha: u32) -> Self {
        Self((red | (green << Self::G_SHIFT) | (blue << Self::B_SHIFT) | (alpha << Self::A_SHIFT)) as i32)
    }

    /// An opaque colour from components.
    pub const fn rgb(red: u32, green: u32, blue: u32) -> Self {
        Self::from_components(red, green, blue, MAXIMUM_BYTE)
    }

    /// The colour `cd` with its alpha replaced.
    pub const fn with_alpha(cd: ColourRGBA, alpha: u32) -> Self {
        Self(cd.opaque_rgb() | ((alpha << Self::A_SHIFT) as i32))
    }

    pub const fn from_rgb(co: i32) -> Self {
        Self(co | ((MAXIMUM_BYTE << Self::A_SHIFT) as i32))
    }

    pub const fn grey(grey: u32, alpha: u32) -> Self {
        Self::from_components(grey, grey, grey, alpha)
    }

    pub const fn from_ip_rgb(co: isize) -> Self {
        let rgb = (co as i32) & Self::RGB_MASK;
        Self(rgb | ((MAXIMUM_BYTE << Self::A_SHIFT) as i32))
    }

    pub const fn without_alpha(&self) -> Self {
        Self(self.0 & Self::RGB_MASK)
    }

    pub const fn opaque(&self) -> Self {
        Self(self.0 | ((MAXIMUM_BYTE << Self::A_SHIFT) as i32))
    }

    pub const fn as_integer(&self) -> i32 {
        self.0
    }

    pub const fn opaque_rgb(&self) -> i32 {
        self.0 & Self::RGB_MASK
    }

    pub const fn get_red(&self) -> u8 {
        (self.0 & 0xff) as u8
    }

    pub const fn get_green(&self) -> u8 {
        ((self.0 >> Self::G_SHIFT) & 0xff) as u8
    }

    pub const fn get_blue(&self) -> u8 {
        ((self.0 >> Self::B_SHIFT) & 0xff) as u8
    }

    pub const fn get_alpha(&self) -> u8 {
        ((self.0 >> Self::A_SHIFT) & 0xff) as u8
    }

    pub fn get_red_component(&self) -> f32 {
        f32::from(self.get_red()) / COMPONENT_MAXIMUM
    }

    pub fn get_green_component(&self) -> f32 {
        f32::from(self.get_green()) / COMPONENT_MAXIMUM
    }

    pub fn get_blue_component(&self) -> f32 {
        f32::from(self.get_blue()) / COMPONENT_MAXIMUM
    }

    pub fn get_alpha_component(&self) -> f32 {
        f32::from(self.get_alpha()) / COMPONENT_MAXIMUM
    }

    pub const fn is_opaque(&self) -> bool {
        self.get_alpha() as u32 == MAXIMUM_BYTE
    }

    /// Halfway between the two colours.
    pub fn mixed_with(&self, other: ColourRGBA) -> ColourRGBA {
        let red = (u32::from(self.get_red()) + u32::from(other.get_red())) / 2;
        let green = (u32::from(self.get_green()) + u32::from(other.get_green())) / 2;
        let blue = (u32::from(self.get_blue()) + u32::from(other.get_blue())) / 2;
        let alpha = (u32::from(self.get_alpha()) + u32::from(other.get_alpha())) / 2;
        ColourRGBA::from_components(red, green, blue, alpha)
    }

    /// `proportion` of the way from this colour to `other`.
    pub fn mixed_with_proportion(&self, other: ColourRGBA, proportion: f64) -> ColourRGBA {
        fn mixed(a: u8, b: u8, proportion: f64) -> u32 {
            double_to_u32(f64::from(a) + (proportion * f64::from(i32::from(b) - i32::from(a))))
        }
        ColourRGBA::from_components(
            mixed(self.get_red(), other.get_red(), proportion),
            mixed(self.get_green(), other.get_green(), proportion),
            mixed(self.get_blue(), other.get_blue(), proportion),
            mixed(self.get_alpha(), other.get_alpha(), proportion),
        )
    }
}

pub const WHITE: ColourRGBA = ColourRGBA::rgb(MAXIMUM_BYTE, MAXIMUM_BYTE, MAXIMUM_BYTE);
pub const BLACK: ColourRGBA = ColourRGBA::rgb(0, 0, 0);

/// An RGBA colour and stroke width to stroke a shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub colour: ColourRGBA,
    pub width: XYPosition,
}

impl Stroke {
    pub const fn new(colour: ColourRGBA, width: XYPosition) -> Self {
        Self { colour, width }
    }

    /// A stroke one pixel wide.
    pub const fn thin(colour: ColourRGBA) -> Self {
        Self { colour, width: 1.0 }
    }

    pub fn width_f(&self) -> f32 {
        self.width as f32
    }
}

/// An RGBA colour to fill a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub colour: ColourRGBA,
}

impl Fill {
    pub const fn new(colour: ColourRGBA) -> Self {
        Self { colour }
    }
}

impl From<ColourRGBA> for Fill {
    fn from(colour: ColourRGBA) -> Self {
        Self { colour }
    }
}

/// A pair of RGBA colours and stroke width to fill and stroke a shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillStroke {
    pub fill: Fill,
    pub stroke: Stroke,
}

impl FillStroke {
    pub const fn new(colour_fill: ColourRGBA, colour_stroke: ColourRGBA, width_stroke: XYPosition) -> Self {
        Self { fill: Fill::new(colour_fill), stroke: Stroke::new(colour_stroke, width_stroke) }
    }

    /// Fill and stroke in one colour.
    pub const fn both(colour_both: ColourRGBA, width_stroke: XYPosition) -> Self {
        Self::new(colour_both, colour_both, width_stroke)
    }
}

/// An element of a gradient: an RGBA colour at a relative position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColourStop {
    pub position: XYPosition,
    pub colour: ColourRGBA,
}

impl ColourStop {
    pub const fn new(position: XYPosition, colour: ColourRGBA) -> Self {
        Self { position, colour }
    }
}

// C++ semantics helpers.

/// `std::max(a, b)`: `(a < b) ? b : a`, so a NaN first argument is returned.
pub fn cpp_max<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a < b { b } else { a }
}

/// `std::min(a, b)`: `(b < a) ? b : a`, so a NaN first argument is returned.
pub fn cpp_min<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if b < a { b } else { a }
}

/// `std::clamp(value, low, high)` as the standard library of the target implements it.
/// The original requires `low <= high`; when it is not (`ViewStyle::GetFrameWidth` with
/// a line height below 3) libstdc++ gives `std::min(std::max(value, low), high)` and the
/// Microsoft library `high < value ? high : value < low ? low : value`. They differ for a
/// value that is not above `high`.
pub fn cpp_clamp<T: PartialOrd + Copy>(value: T, low: T, high: T) -> T {
    if cfg!(target_env = "msvc") {
        if high < value {
            high
        } else if value < low {
            low
        } else {
            value
        }
    } else {
        cpp_min(cpp_max(value, low), high)
    }
}

/// A double converted to a 32-bit integer the way the target's own instruction does it:
/// truncated, with NaN and out of range values giving `i32::MIN` on x64, and on ARM64 0 for
/// NaN and the nearest integer for what is out of range.
pub fn trunc_i32(value: f64) -> i32 {
    if cfg!(target_arch = "aarch64") {
        return value as i32;
    }
    if value.is_nan() || value >= 2_147_483_648.0 || value <= -2_147_483_649.0 { i32::MIN } else { value as i32 }
}

/// `std::lround` with Windows' 32-bit `long`: rounded half away from zero, with NaN and
/// out of range values giving 0 from the Microsoft library and `i32::MIN` from MinGW's.
pub fn lround(value: f64) -> i32 {
    let rounded = value.round();
    if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&rounded) {
        rounded as i32
    } else if cfg!(target_env = "msvc") {
        0
    } else {
        i32::MIN
    }
}

/// `static_cast<unsigned int>(double)` as x64 compilers do it: truncated to a 64-bit
/// integer whose low 32 bits are kept. ARM64 gives 0 for NaN and the nearest integer for
/// what is out of range.
pub fn double_to_u32(value: f64) -> u32 {
    if cfg!(target_arch = "aarch64") {
        return value as u32;
    }
    // -2^63; 2^63 is its exact opposite, which an i64 cannot hold.
    const LOWEST: f64 = i64::MIN as f64;
    let wide = if value.is_nan() || value >= -LOWEST || value < LOWEST {
        i64::MIN
    } else {
        value as i64
    };
    wide as u32
}
