// Scintilla geometry and colour calculations for the native editor.
// Copyright 2020 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

#[repr(C)]
struct Rectangle {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[repr(C)]
struct Interval {
    left: f64,
    right: f64,
}

// Preserve the first argument on ties, including signed zero and NaN.
fn minimum(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn maximum(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if high < value {
        high
    } else {
        value
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_clamp(mut rect: Rectangle, edge: c_int, position: f64) -> Rectangle {
    match edge {
        0 => rect.left = clamp(position, rect.left, rect.right),
        1 => rect.top = clamp(position, rect.top, rect.bottom),
        3 => rect.right = clamp(position, rect.left, rect.right),
        _ => rect.bottom = clamp(position, rect.top, rect.bottom),
    }
    rect
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_side(mut rect: Rectangle, edge: c_int, size: f64) -> Rectangle {
    match edge {
        0 => rect.right = minimum(rect.left + size, rect.right),
        1 => rect.bottom = minimum(rect.top + size, rect.bottom),
        3 => rect.left = maximum(rect.left, rect.right - size),
        _ => rect.top = maximum(rect.top, rect.bottom - size),
    }
    rect
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_intersection(a: Interval, b: Interval) -> Interval {
    let left = maximum(a.left, b.left);
    let right = minimum(a.right, b.right);
    Interval {
        left,
        right: if right >= left { right } else { left },
    }
}

fn align(x: f64, divisions: f64, rounding: impl FnOnce(f64) -> f64) -> f64 {
    rounding(x * divisions) / divisions
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_align(value: f64, divisions: c_int) -> f64 {
    align(value, f64::from(divisions), f64::round)
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_floor(value: f64, divisions: c_int) -> f64 {
    align(value, f64::from(divisions), f64::floor)
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_ceil(value: f64, divisions: c_int) -> f64 {
    align(value, f64::from(divisions), f64::ceil)
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_align_rect(
    rect: Rectangle,
    divisions: c_int,
    outside: bool,
) -> Rectangle {
    let divisions = f64::from(divisions);
    Rectangle {
        left: align(
            rect.left,
            divisions,
            if outside { f64::floor } else { f64::round },
        ),
        top: align(rect.top, divisions, f64::floor),
        right: align(
            rect.right,
            divisions,
            if outside { f64::ceil } else { f64::round },
        ),
        bottom: align(rect.bottom, divisions, f64::floor),
    }
}

fn mix_channels(a: u32, b: u32, channel: impl Fn(u32, u32) -> u32) -> u32 {
    let mut result = 0;
    for shift in [0, 8, 16, 24] {
        result |= channel((a >> shift) & 0xff, (b >> shift) & 0xff) << shift;
    }
    result
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_mix(a: u32, b: u32) -> u32 {
    mix_channels(a, b, |left, right| (left + right) / 2)
}

#[unsafe(no_mangle)]
extern "C" fn notex_geometry_mix_proportion(a: u32, b: u32, proportion: f64) -> u32 {
    mix_channels(a, b, |left, right| {
        let left = f64::from(left);
        (left + proportion * (f64::from(right) - left)) as u32
    })
}
