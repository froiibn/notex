//! Print-view filtering, print colours, page limits and wrapped-line pagination.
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
    first: isize,
    last: isize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    draw: u32,
    pad: u32,
}
#[repr(C)]
struct Line {
    document: isize,
    visible: isize,
    x: i32,
    subline: i32,
    rect: Rect,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe extern "C" {
    fn notex_edit_view_inverted_light(colour: u32) -> u32;
}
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
unsafe fn set(c: *mut c_void, f: Call, op: u32, index: usize, value: isize) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            index,
            Value {
                integer: value,
                ..Value::default()
            },
        )
    }?;
    Ok(())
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
unsafe fn number(c: *mut c_void, f: Call, line: isize) -> Result<(), ()> {
    let number = line.wrapping_add(1);
    let negative = number < 0;
    let mut magnitude = number.unsigned_abs();
    let mut bytes = [0u8; 32];
    let mut start = bytes.len();
    loop {
        start -= 1;
        bytes[start] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    if negative {
        start -= 1;
        bytes[start] = b'-';
    }
    unsafe {
        invoke(
            c,
            f,
            30,
            0,
            Value {
                data: bytes[start..].as_ptr().cast_mut().cast(),
                length: bytes.len() - start,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<isize, ()> {
    unsafe { get(c, f, 0, 0) }?;
    unsafe { get(c, f, 1, 0) }?;
    unsafe { set(c, f, 2, 0, 0) }?;
    let mut number_index = -1i32;
    let mut margin = 0usize;
    while margin < unsafe { get(c, f, 3, 0) }?.length {
        if unsafe { int(c, f, 4, margin) }? == 1 && unsafe { int(c, f, 5, margin) }? > 0 {
            number_index = margin as i32;
        } else {
            unsafe { set(c, f, 6, margin, 0) }?;
        }
        margin += 1;
    }
    unsafe { set(c, f, 2, 1, 0) }?;
    let zoom = unsafe { int(c, f, 7, 0) }?;
    unsafe { set(c, f, 2, 2, zoom) }?;
    unsafe { set(c, f, 2, 3, 0) }?;
    unsafe { set(c, f, 2, 4, 0) }?;
    unsafe { get(c, f, 8, 0) }?;
    unsafe { get(c, f, 9, 0) }?;
    for index in 5..=7 {
        unsafe { set(c, f, 2, index, 0) }?;
    }
    let mode = unsafe { int(c, f, 10, 0) }?;
    let end = if mode == 4 {
        33
    } else {
        unsafe { get(c, f, 11, 0) }?.length
    };
    for style in 0..end {
        match mode {
            1 => {
                let colours = unsafe { get(c, f, 12, style) }?;
                let fore = unsafe { notex_edit_view_inverted_light(colours.integer as u32) };
                unsafe { set(c, f, 13, style, fore as isize) }?;
                let back = unsafe { get(c, f, 12, style) }?.length as u32;
                let back = unsafe { notex_edit_view_inverted_light(back) };
                unsafe { set(c, f, 14, style, back as isize) }?;
            }
            2 => {
                unsafe { set(c, f, 13, style, 0xff000000u32 as isize) }?;
                unsafe { set(c, f, 14, style, 0xffffffffu32 as isize) }?;
            }
            3 | 4 => {
                unsafe { set(c, f, 14, style, 0xffffffffu32 as isize) }?;
            }
            _ => {}
        }
    }
    if mode != 5 {
        unsafe { set(c, f, 14, 33, 0xffffffffu32 as isize) }?;
    }
    unsafe { set(c, f, 2, 8, 0) }?;
    unsafe { set(c, f, 2, 9, 0) }?;
    unsafe { get(c, f, 15, 0) }?;
    let mut number_width = 0i32;
    if number_index >= 0 {
        number_width = unsafe { get(c, f, 16, 0) }?.real as i32;
        unsafe { set(c, f, 6, number_index as usize, number_width as isize) }?;
        unsafe { get(c, f, 15, 0) }?;
    }
    let mask = unsafe { int(c, f, 17, 2) }? as u32 & !0x01e00000;
    unsafe { set(c, f, 2, 10, mask as i32 as isize) }?;
    let lines_in_area = r.bottom.wrapping_sub(r.top) / (unsafe { int(c, f, 17, 0) }? as i32);
    let first = unsafe { at(c, f, 18, r.first) }?;
    let maximum = unsafe { at(c, f, 18, r.last) }?;
    let last = (first.wrapping_add(lines_in_area as isize).wrapping_sub(1))
        .max(first)
        .min(maximum);
    let mut end = unsafe { int(c, f, 19, 0) }?;
    if last < unsafe { int(c, f, 20, 0) }? {
        end = unsafe { at(c, f, 21, last.wrapping_add(1)) }?;
    }
    unsafe { at(c, f, 22, end) }?;
    let x = (unsafe { int(c, f, 17, 1) }? as i32).wrapping_add(r.left);
    let mut y = r.top;
    let mut document = first;
    let mut position = r.first;
    let mut visible = 0i32;
    let mut width = r
        .right
        .wrapping_sub(r.left)
        .wrapping_sub(unsafe { int(c, f, 17, 1) }? as i32);
    if unsafe { int(c, f, 23, 0) }? == 0 {
        width = 0x7ffffff;
    }
    while document <= last && y < r.bottom {
        unsafe { get(c, f, 24, 0) }?;
        let bounds = unsafe {
            invoke(c, f, 37, 0, Value { integer: document, ..Value::default() })
        }?;
        let next = bounds.integer;
        let start = bounds.length as isize;
        unsafe {
            invoke(
                c,
                f,
                25,
                0,
                Value {
                    integer: document,
                    length: next.wrapping_sub(start).wrapping_add(1) as i32 as usize,
                    ..Value::default()
                },
            )
        }?;
        unsafe { set(c, f, 26, 0, width as isize) }?;
        unsafe { set(c, f, 27, 0, 0) }?;
        let mut rect = Rect {
            left: r.left as f64,
            top: y as f64,
            right: r.right.wrapping_sub(1) as f64,
            bottom: y.wrapping_add(unsafe { int(c, f, 17, 0) }? as i32) as f64,
        };
        if visible == 0 {
            let within = position.wrapping_sub(unsafe { at(c, f, 21, document) }?);
            let mut sub = 0i32;
            while sub < (unsafe { int(c, f, 28, 0) }? as i32).wrapping_sub(1) {
                if unsafe { at(c, f, 29, sub as isize) }? <= within
                    && unsafe { at(c, f, 29, sub.wrapping_add(1) as isize) }? >= within
                {
                    visible = sub.wrapping_neg();
                }
                sub += 1;
            }
            let count = unsafe { int(c, f, 28, 0) }? as i32;
            if count > 1 && within >= unsafe { at(c, f, 29, count.wrapping_sub(1) as isize) }? {
                visible = count.wrapping_sub(1).wrapping_neg();
            }
        }
        if r.draw != 0
            && number_width != 0
            && y.wrapping_add(unsafe { int(c, f, 17, 0) }? as i32) <= r.bottom
            && visible >= 0
        {
            unsafe { number(c, f, document) }?;
            let mut number_rect = Rect {
                right: rect.left + number_width as f64,
                ..rect
            };
            number_rect.left = number_rect.right - unsafe { get(c, f, 31, 0) }?.real;
            unsafe { get(c, f, 32, 0) }?;
            unsafe {
                invoke(
                    c,
                    f,
                    33,
                    0,
                    Value {
                        rect: number_rect,
                        real: y as f64,
                        ..Value::default()
                    },
                )
            }?;
            unsafe { get(c, f, 34, 0) }?;
        }
        unsafe { get(c, f, 32, 0) }?;
        let mut sub = 0i32;
        while sub < unsafe { int(c, f, 28, 0) }? as i32 {
            if y.wrapping_add(unsafe { int(c, f, 17, 0) }? as i32) <= r.bottom {
                if visible >= 0 {
                    if r.draw != 0 {
                        rect.top = y as f64;
                        rect.bottom = y.wrapping_add(unsafe { int(c, f, 17, 0) }? as i32) as f64;
                        let line = Line {
                            document,
                            visible: visible as isize,
                            x,
                            subline: sub,
                            rect,
                        };
                        unsafe {
                            invoke(
                                c,
                                f,
                                35,
                                0,
                                Value {
                                    data: (&line as *const Line).cast_mut().cast(),
                                    ..Value::default()
                                },
                            )
                        }?;
                    }
                    y = y.wrapping_add(unsafe { int(c, f, 17, 0) }? as i32);
                }
                visible = visible.wrapping_add(1);
                if sub == (unsafe { int(c, f, 28, 0) }? as i32).wrapping_sub(1) {
                    position = unsafe { at(c, f, 21, document.wrapping_add(1)) }?;
                } else {
                    let bounds = unsafe {
                        invoke(c, f, 38, 0, Value { integer: sub as isize, ..Value::default() })
                    }?;
                    position = position.wrapping_add(bounds.integer.wrapping_sub(bounds.length as isize));
                }
            }
            sub += 1;
        }
        document = document.wrapping_add(1);
        unsafe { get(c, f, 36, 0) }?;
    }
    unsafe { get(c, f, 0, 0) }?;
    Ok(position)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_print(
    c: *mut c_void,
    f: Call,
    request: *const Request,
    result: *mut isize,
) -> bool {
    match unsafe { run(c, f, *request) } {
        Ok(value) => {
            unsafe { *result = value };
            true
        }
        Err(()) => false,
    }
}
