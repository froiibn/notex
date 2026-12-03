//! Decoration runs, matching-brace and change-history indicator orchestration.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Value {
    integer: isize,
    real: f64,
    rect: Rect,
    data: *mut c_void,
    length: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Request {
    line: isize,
    end: isize,
    x: i32,
    subline: i32,
    minimum: i32,
    flags: u32,
    rect: Rect,
}
#[repr(C)]
struct Draw {
    start: isize,
    end: isize,
    second: isize,
    indicator: i32,
    state: i32,
    value: i32,
    bidi: u32,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(
    c: *mut c_void,
    f: Call,
    op: u32,
    index: usize,
    mut v: Value,
) -> Result<Value, ()> {
    if unsafe { f(c, op, index, &mut v) } {
        Ok(v)
    } else {
        Err(())
    }
}
unsafe fn get(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<Value, ()> {
    unsafe { invoke(c, f, op, index, Value::default()) }
}
unsafe fn int(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, index) }?.integer)
}
unsafe fn at(c: *mut c_void, f: Call, op: u32, position: isize) -> Result<isize, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            op,
            0,
            Value {
                integer: position,
                ..Value::default()
            },
        )
    }?
    .integer)
}
unsafe fn draw(c: *mut c_void, f: Call, draw: Draw) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            13,
            0,
            Value {
                data: (&draw as *const Draw).cast_mut().cast(),
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn known(
    c: *mut c_void,
    f: Call,
    indicator: i32,
    start: isize,
    end: isize,
    second: isize,
) -> Result<(), ()> {
    let bidi = unsafe { int(c, f, 14, 0) }? != 0;
    unsafe {
        draw(
            c,
            f,
            Draw {
                start,
                end,
                second,
                indicator,
                state: 0,
                value: 1,
                bidi: bidi as u32,
            },
        )
    }
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let origin = unsafe { int(c, f, 0, 0) }?;
    let first = unsafe { int(c, f, 1, 0) }?;
    let end = origin.wrapping_add(r.end);
    let view = unsafe { get(c, f, 3, 0) }?;
    let pointers = view.data.cast::<*const c_void>();
    for index in 0..view.length {
        let pointer = unsafe { *pointers.add(index) };
        unsafe {
            invoke(
                c,
                f,
                4,
                0,
                Value {
                    data: pointer.cast_mut(),
                    ..Value::default()
                },
            )
        }?;
        let indicator = unsafe { int(c, f, 5, 0) }?;
        if (r.flags & 1 != 0) == (unsafe { int(c, f, 6, indicator as usize) }? != 0) {
            let mut start = origin.wrapping_add(first);
            while start < end {
                let run = unsafe {
                    invoke(
                        c,
                        f,
                        7,
                        0,
                        Value {
                            integer: start,
                            ..Value::default()
                        },
                    )
                }?;
                let next = (run.length as isize).min(end);
                let value = unsafe { at(c, f, 8, start) }? as i32;
                if value != 0 {
                    let indicator = unsafe { int(c, f, 5, 0) }?;
                    let hover = unsafe { int(c, f, 9, indicator as usize) }? != 0 && {
                        let position = unsafe { int(c, f, 10, 0) }?;
                        position >= run.integer && position < run.length as isize
                    };
                    let second = unsafe { at(c, f, 11, run.integer.wrapping_add(1)) }?;
                    let metadata = unsafe { get(c, f, 12, 0) }?;
                    unsafe {
                        draw(
                            c,
                            f,
                            Draw {
                                indicator: metadata.integer as i32,
                                start: start.wrapping_sub(origin),
                                end: next.wrapping_sub(origin),
                                second: second.wrapping_sub(origin),
                                state: hover as i32,
                                value,
                                bidi: metadata.length as u32,
                            },
                        )
                    }?;
                }
                start = next;
            }
        }
    }
    if (unsafe { int(c, f, 15, 0) }? != 0 && unsafe { int(c, f, 16, 0) }? == 34)
        || (unsafe { int(c, f, 17, 0) }? != 0 && unsafe { int(c, f, 16, 0) }? == 35)
    {
        let indicator = if unsafe { int(c, f, 16, 0) }? == 34 {
            unsafe { int(c, f, 18, 0) }?
        } else {
            unsafe { int(c, f, 19, 0) }?
        } as i32;
        if (r.flags & 1 != 0) == (unsafe { int(c, f, 6, indicator as usize) }? != 0) {
            let begin = origin.wrapping_add(first);
            for brace in 0..2 {
                let position = unsafe { int(c, f, 20, brace) }?;
                if position >= begin && position < end {
                    let offset = unsafe { int(c, f, 20, brace) }?.wrapping_sub(origin);
                    if offset < unsafe { int(c, f, 21, 0) }? {
                        let position = unsafe { int(c, f, 20, brace) }?;
                        let last =
                            unsafe { at(c, f, 11, position.wrapping_add(1)) }?.wrapping_sub(origin);
                        unsafe { known(c, f, indicator, offset, last, last) }?;
                    }
                }
            }
        }
    }
    if unsafe { int(c, f, 22, 0) }? & 4 != 0 {
        let mut start = origin.wrapping_add(first);
        while start < end {
            let run_end = unsafe { at(c, f, 23, start) }?;
            let next = run_end.min(end);
            let edition = unsafe { at(c, f, 24, start) }? as i32;
            if edition != 0 {
                let indicator = edition.wrapping_sub(1).wrapping_mul(2).wrapping_add(36);
                let second = unsafe { at(c, f, 11, start.wrapping_add(1)) }?;
                unsafe {
                    known(
                        c,
                        f,
                        indicator,
                        start.wrapping_sub(origin),
                        next.wrapping_sub(origin),
                        second.wrapping_sub(origin),
                    )
                }?;
            }
            start = next;
        }
        let mut start = origin.wrapping_add(first);
        while start <= end {
            let editions = unsafe { at(c, f, 25, start) }? as u32;
            let second = unsafe { at(c, f, 11, start.wrapping_add(1)) }?;
            for edition in 0..4 {
                if editions & (1 << edition) != 0 {
                    let indicator = edition * 2 + 37;
                    unsafe {
                        known(
                            c,
                            f,
                            indicator,
                            start.wrapping_sub(origin),
                            second.wrapping_sub(origin),
                            second.wrapping_sub(origin),
                        )
                    }?;
                }
            }
            start = unsafe { at(c, f, 26, start) }?;
        }
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_indicators(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
