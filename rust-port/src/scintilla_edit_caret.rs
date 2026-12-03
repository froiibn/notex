// Geometry for the native Scintilla caret painter.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

const BLOCK: c_int = 2;
const BAR: c_int = 3;

#[repr(C)]
struct Placement {
    left: f64,
    top: f64,
    right: f64,
    invert_text: bool,
}

#[unsafe(no_mangle)]
extern "C" fn notex_edit_caret_placement(
    caret_x: f64,
    origin: c_int,
    top: f64,
    bottom: f64,
    measured_width: f64,
    average_width: f64,
    line_width: c_int,
    shape: c_int,
    dragging: bool,
    draw_bar: bool,
    ime_block: bool,
    can_invert: bool,
) -> Placement {
    let x = caret_x + f64::from(origin);
    let block_width = if measured_width < 3.0 {
        3.0
    } else {
        measured_width
    };
    if !dragging && shape == BAR && draw_bar {
        let left = x + 1.0;
        return Placement {
            left,
            top: bottom - 2.0,
            right: left + block_width - 1.0,
            invert_text: false,
        };
    }
    if !dragging && (shape == BLOCK || ime_block) {
        return Placement {
            left: x,
            top,
            right: x + if can_invert {
                block_width
            } else {
                average_width
            },
            invert_text: can_invert,
        };
    }
    let overlap = if caret_x > 0.0 {
        f64::from(0.51_f32)
    } else {
        0.0
    };
    let left = (x - overlap).round();
    Placement {
        left,
        top,
        right: left + f64::from(line_width),
        invert_text: false,
    }
}
