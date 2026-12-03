//! Per-line ordered tab stop policies over typed native storage.
use std::ffi::c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_tabs(
    context: *mut c_void,
    callback: Callback,
    kind: u32,
    line: isize,
    value: isize,
) -> isize {
    let call = |op, a, b| {
        let mut result = 0;
        if unsafe { callback(context, op, a, b, &mut result) } {
            Some(result)
        } else {
            None
        }
    };
    let run = || -> Option<isize> {
        if kind == 0 {
            return call(12, 0, 0);
        }
        if line < 0 {
            return Some(0);
        }
        if kind == 1 || kind == 2 {
            if call(0, 0, 0)? != 0 {
                call(1, line, 0)?;
                call(if kind == 1 { 2 } else { 3 }, line, value)?;
            }
            return Some(0);
        }
        if kind == 3 {
            if call(0, 0, 0)? > line {
                call(5, line, 0)?;
                call(6, line, 0)?;
            }
            return Some(0);
        }
        if kind == 5 {
            if line == isize::MAX { return call(13, 0, 0); }
            call(1, line.wrapping_add(1), 0)?;
            if call(4, line, 0)? == 0 {
                call(10, line, 0)?;
            }
        } else if line >= call(0, 0, 0)? {
            return Some(0);
        }
        if call(4, line, 0)? == 0 {
            return Some(0);
        }
        if kind == 4 {
            call(7, line, 0)?;
            return Some(1);
        }
        let count = call(8, line, 0)?;
        let (mut low, mut high) = (0, count);
        while low < high {
            let middle = low + (high - low) / 2;
            let tab = call(9, line, middle)?;
            if tab < value || (kind == 6 && tab == value) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if kind == 6 {
            return if low < count {
                call(9, line, low)
            } else {
                Some(0)
            };
        }
        if low == count || call(9, line, low)? != value {
            call(11, line, low)?;
            return Some(1);
        }
        Some(0)
    };
    run().unwrap_or(0)
}
