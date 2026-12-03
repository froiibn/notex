// Locate wrapped Scintilla sublines and the byte endpoints used for coordinates.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, slice};

const LINE_END: c_int = 1;
const SUBLINE_END: c_int = 2;

unsafe fn wrap_starts<'a>(pointer: *const c_int, lines: c_int) -> &'a [c_int] {
    if lines <= 1 || pointer.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, (lines - 1) as usize) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_subline_from_position(
    starts: *const c_int,
    lines: c_int,
    before_eol: c_int,
    position: c_int,
    point_end: c_int,
) -> c_int {
    if lines <= 1 || position >= before_eol {
        return lines - 1;
    }
    let starts = unsafe { wrap_starts(starts, lines) };
    let position = position.saturating_sub(c_int::from(point_end & SUBLINE_END != 0));
    starts.partition_point(|&start| start <= position) as c_int
}

#[repr(C)]
struct PointLocation {
    line: c_int,
    anchor: c_int,
    endpoint: c_int,
    measure_x: bool,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_subline_point_location(
    starts: *const c_int,
    lines: c_int,
    before_eol: c_int,
    total_bytes: c_int,
    position: c_int,
    point_end: c_int,
) -> PointLocation {
    let mut location = PointLocation {
        line: 0,
        anchor: 0,
        endpoint: 0,
        measure_x: false,
    };
    if lines <= 0 || position < 0 {
        return location;
    }

    let starts = unsafe { wrap_starts(starts, lines) };
    let row_start = |row: usize| row.checked_sub(1).map_or(0, |index| starts[index]);
    let prefer_earlier = point_end & SUBLINE_END != 0;
    let row = if prefer_earlier {
        starts.partition_point(|&start| start < position)
    } else {
        starts.partition_point(|&start| start <= position)
    };
    location.line = row as c_int;
    location.anchor = row_start(row);
    if position <= starts.get(row).copied().unwrap_or(before_eol) {
        location.endpoint = position;
        location.measure_x = true;
    } else if point_end & LINE_END != 0 {
        location.endpoint = total_bytes;
        location.measure_x = true;
    } else if row > 0 && position == location.anchor {
        // An EOL-only final row can inherit the prior row's exact boundary coordinate.
        location.anchor = row_start(row - 1);
        location.endpoint = position;
        location.measure_x = true;
    }
    location
}
