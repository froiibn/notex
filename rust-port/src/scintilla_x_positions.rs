// Compact text displacement and horizontal hit testing in Scintilla.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

type ReadPosition = unsafe extern "C" fn(*const c_void, isize) -> f64;

#[unsafe(no_mangle)]
extern "C" fn notex_x_positions_pack(mean: f64, index: c_int, position: f64) -> f32 {
    let expected = mean * f64::from(index);
    let packed = (position - expected) as f32;
    let restored = f64::from(packed) + expected;
    // Keep an integer GDI coordinate from rounding just below the pixel.
    if position > restored && position.floor() > restored.floor() && packed + 1.0 > packed {
        packed.next_up()
    } else {
        packed
    }
}

fn find_before(
    x: f64,
    mut lower: isize,
    mut upper: isize,
    position: impl Fn(isize) -> f64,
) -> isize {
    loop {
        let distance = upper - lower;
        let middle = lower + distance / 2 + distance % 2;
        if x < position(middle) {
            upper = middle - 1;
        } else {
            lower = middle;
        }
        if lower >= upper {
            return lower;
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_x_find_before(
    x: f64,
    lower: isize,
    upper: isize,
    context: *const c_void,
    read: ReadPosition,
) -> c_int {
    find_before(x, lower, upper, |at| unsafe { read(context, at) }) as c_int
}

#[unsafe(no_mangle)]
extern "C" fn notex_x_find_position(
    x: f64,
    lower: isize,
    upper: isize,
    character: bool,
    context: *const c_void,
    read: ReadPosition,
) -> c_int {
    let position = |at| unsafe { read(context, at) };
    let mut at = find_before(x, lower, upper, position);
    while at < upper {
        let next = position(at + 1);
        let boundary = if character {
            next
        } else {
            (position(at) + next) / 2.0
        };
        if x < boundary {
            return at as c_int;
        }
        at += 1;
    }
    upper as c_int
}
