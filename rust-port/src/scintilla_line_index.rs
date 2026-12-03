//! LineStartIndex policy; native Partitioning storage is accessed by callbacks.
//! Original: scintilla/src/CellBuffer.cxx, Neil Hodgson, Scintilla license.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(
    context: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
) -> Option<isize> {
    let mut result = 0;
    unsafe { native(context, operation, a, b, &mut result) }.then_some(result)
}
fn narrow(value: isize, wide: bool) -> isize {
    if wide { value } else { value as i32 as isize }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_allocate(
    context: *mut c_void,
    native: Native,
    refs: *mut i32,
    lines: isize,
    wide: bool,
) -> bool {
    unsafe { *refs = (*refs).wrapping_add(1) };
    let Some(partitions) = (unsafe { call(context, native, 0, 0, 0) }) else {
        return false;
    };
    let Some(mut length) = (unsafe { call(context, native, 1, partitions, 0) }) else {
        return false;
    };
    let Some(mut line) = (unsafe { call(context, native, 0, 0, 0) }) else {
        return false;
    };
    while line < lines {
        length = length.wrapping_add(1);
        if unsafe { call(context, native, 2, narrow(line, wide), narrow(length, wide)) }.is_none() {
            return false;
        }
        line = line.wrapping_add(1);
    }
    unsafe { *refs == 1 }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_release(
    context: *mut c_void,
    native: Native,
    refs: *mut i32,
) -> bool {
    if unsafe { *refs == 1 } && unsafe { call(context, native, 3, 0, 0) }.is_none() {
        return false;
    }
    unsafe {
        *refs = (*refs).wrapping_sub(1);
        *refs == 0
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_index_active(refs: i32) -> bool {
    refs > 0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_width(
    context: *mut c_void,
    native: Native,
    line: isize,
    wide: bool,
) -> isize {
    let line = narrow(line, wide);
    let Some(following) =
        (unsafe { call(context, native, 1, narrow(line.wrapping_add(1), wide), 0) })
    else {
        return 0;
    };
    let Some(current) = (unsafe { call(context, native, 1, line, 0) }) else {
        return 0;
    };
    // Native POS subtraction is performed before widening to Sci::Position.
    narrow(following.wrapping_sub(current), wide)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_set_width(
    context: *mut c_void,
    native: Native,
    line: isize,
    width: isize,
    wide: bool,
) {
    let current = unsafe { notex_cell_index_width(context, native, line, wide) };
    let _ = unsafe {
        call(
            context,
            native,
            5,
            narrow(line, wide),
            narrow(width.wrapping_sub(current), wide),
        )
    };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_reserve(context: *mut c_void, native: Native, lines: isize) {
    let Some(partitions) = (unsafe { call(context, native, 0, 0, 0) }) else {
        return;
    };
    if lines > partitions {
        let _ = unsafe { call(context, native, 4, lines, 0) };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_index_insert(
    context: *mut c_void,
    native: Native,
    line: isize,
    lines: isize,
    wide: bool,
) {
    let line = narrow(line, wide);
    let Some(position) =
        (unsafe { call(context, native, 1, narrow(line.wrapping_sub(1), wide), 0) })
    else {
        return;
    };
    let start = narrow(position.wrapping_add(1), wide);
    let mut offset = 0;
    while offset < narrow(lines, wide) {
        if unsafe {
            call(
                context,
                native,
                2,
                narrow(line.wrapping_add(offset), wide),
                narrow(start.wrapping_add(offset), wide),
            )
        }
        .is_none()
        {
            return;
        }
        offset += 1;
    }
}
