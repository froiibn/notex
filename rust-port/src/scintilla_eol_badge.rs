// Layout for Scintilla's end-of-line annotation badges.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

#[repr(C)]
struct Badge {
    left: f64,
    right: f64,
    text_left: f64,
    text_right: f64,
    ends: c_int,
}

fn end_padding(side: c_int, height: f64) -> f64 {
    match side {
        0x01 | 0x10 => 1.0,
        0x02 | 0x20 => height / 2.0,
        _ => height / 3.0,
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_eol_badge_layout(
    mode: c_int,
    height: f64,
    annotation_width: f64,
    start_x: c_int,
    line_end_x: f64,
    subline_x: f64,
    virtual_space: f64,
    average_width: f64,
    fold_width: f64,
    has_fold_text: bool,
) -> Badge {
    let (left_pad, right_pad) = match mode {
        ..2 => (0.0, 0.0),
        2 => (1.0, 1.0),
        _ => (
            end_padding(mode & 0x0f, height),
            end_padding(mode & 0xf0, height),
        ),
    };
    let badge_width = (annotation_width + left_pad + right_pad) as c_int;
    let mut left = f64::from(start_x) + line_end_x - subline_x + virtual_space + average_width;
    if has_fold_text {
        left += f64::from(fold_width as c_int) + average_width;
    }
    let right = left + f64::from(badge_width);
    Badge {
        left,
        right,
        text_left: left + left_pad,
        text_right: right - right_pad,
        ends: mode & 0xff,
    }
}
