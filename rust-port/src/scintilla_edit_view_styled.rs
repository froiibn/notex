//! Styled annotation text segmentation, measurement, painting and header accessors.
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
    offset: i32,
    phase: i32,
    start: usize,
    length: usize,
    rect: Rect,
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
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_styled_text_line_length(
    text: *const u8,
    length: usize,
    start: usize,
) -> usize {
    let mut current = start;
    while current < length && unsafe { *text.add(current) } != b'\n' {
        current += 1;
    }
    current.wrapping_sub(start)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_styled_text_style_at(
    multiple: bool,
    style: usize,
    styles: *const u8,
    index: usize,
) -> usize {
    if multiple {
        (unsafe { *styles.add(index) }) as usize
    } else {
        style
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_max_width(previous: i32, width: f64) -> i32 {
    let capped = if (i32::MAX as f64) < width {
        i32::MAX as f64
    } else {
        width
    };
    previous.max(capped as i32)
}
unsafe fn width(
    c: *mut c_void,
    f: Call,
    offset: i32,
    begin: usize,
    length: usize,
) -> Result<i32, ()> {
    let mut width = 0i32;
    let mut start = 0usize;
    while start < length {
        let style = unsafe { get(c, f, 4, begin.wrapping_add(start)) }?.integer as i32;
        let mut end = start;
        while end.wrapping_add(1) < length
            && unsafe { get(c, f, 4, begin.wrapping_add(end).wrapping_add(1)) }?.integer as i32
                == style
        {
            end += 1;
        }
        let part = unsafe {
            invoke(
                c,
                f,
                5,
                style.wrapping_add(offset) as isize as usize,
                Value {
                    integer: begin.wrapping_add(start) as isize,
                    length: end - start + 1,
                    ..Value::default()
                },
            )
        }?
        .real;
        width = width.wrapping_add(part as i32);
        start = end + 1;
    }
    Ok(width)
}
unsafe fn run(c: *mut c_void, f: Call, op: u32, r: Request) -> Result<i32, ()> {
    match op {
        0 => unsafe { width(c, f, r.offset, r.start, r.length) },
        1 => {
            let mut widest = 0i32;
            let mut start = 0usize;
            while start < unsafe { get(c, f, 2, 0) }?.length {
                let bytes = unsafe { get(c, f, 7, 0) }?;
                let length = unsafe {
                    notex_styled_text_line_length(bytes.data.cast(), bytes.length, start)
                };
                let measured = if unsafe { get(c, f, 0, 0) }?.integer != 0 {
                    unsafe { width(c, f, r.offset, start, length) }?
                } else {
                    let style = unsafe { get(c, f, 1, 0) }?
                        .length
                        .wrapping_add(r.offset as usize);
                    unsafe {
                        invoke(
                            c,
                            f,
                            5,
                            style,
                            Value {
                                integer: start as isize,
                                length,
                                ..Value::default()
                            },
                        )
                    }?
                    .real as i32
                };
                widest = widest.max(measured);
                start = start.wrapping_add(length).wrapping_add(1);
            }
            Ok(widest)
        }
        2 => {
            if unsafe { get(c, f, 0, 0) }?.integer != 0 {
                let mut x = r.rect.left as i32;
                let mut i = 0usize;
                while i < r.length {
                    let mut end = i;
                    let style = unsafe { get(c, f, 4, i.wrapping_add(r.start)) }?.integer as usize;
                    while end < r.length - 1
                        && unsafe { get(c, f, 4, r.start.wrapping_add(end).wrapping_add(1)) }?
                            .integer as usize
                            == style
                    {
                        end += 1;
                    }
                    let style = style.wrapping_add(r.offset as usize);
                    let count = end - i + 1;
                    let measured = unsafe {
                        invoke(
                            c,
                            f,
                            5,
                            style,
                            Value {
                                integer: r.start.wrapping_add(i) as isize,
                                length: count,
                                ..Value::default()
                            },
                        )
                    }?
                    .real as i32;
                    let rect = Rect {
                        left: x as f64,
                        right: x.wrapping_add(measured).wrapping_add(1) as f64,
                        ..r.rect
                    };
                    unsafe {
                        invoke(
                            c,
                            f,
                            6,
                            style,
                            Value {
                                integer: r.start.wrapping_add(i) as isize,
                                length: count,
                                rect,
                                real: r.rect.top,
                                ..Value::default()
                            },
                        )
                    }?;
                    x = x.wrapping_add(measured);
                    i = end + 1;
                }
            } else {
                let style = unsafe { get(c, f, 1, 0) }?
                    .length
                    .wrapping_add(r.offset as usize);
                unsafe {
                    invoke(
                        c,
                        f,
                        6,
                        style,
                        Value {
                            integer: r.start as isize,
                            length: r.length,
                            rect: r.rect,
                            real: r.rect.top,
                            ..Value::default()
                        },
                    )
                }?;
            }
            Ok(0)
        }
        _ => Err(()),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_styled(
    c: *mut c_void,
    f: Call,
    op: u32,
    request: *const Request,
    result: *mut i32,
) -> bool {
    match unsafe { run(c, f, op, *request) } {
        Ok(value) => {
            unsafe { *result = value };
            true
        }
        Err(()) => false,
    }
}
