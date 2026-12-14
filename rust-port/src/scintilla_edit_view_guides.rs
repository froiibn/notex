//! Indentation look-ahead, pixel guide copying, tab-arrow geometry and print inversion.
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
struct Point {
    x: f64,
    y: f64,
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
    visible: isize,
    x: i32,
    subline: i32,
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
unsafe fn int(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, index) }?.integer)
}
unsafe fn document(c: *mut c_void, f: Call, op: u32, line: isize) -> Result<isize, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            op,
            0,
            Value {
                integer: line,
                ..Value::default()
            },
        )
    }?
    .integer)
}
unsafe fn guides(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let mode = unsafe { int(c, f, 0, 0) }?;
    if (mode == 2 || mode == 3) && r.subline == 0 {
        let start = unsafe { document(c, f, 1, r.line) }?;
        let mut indent = unsafe { document(c, f, 2, r.line) }? as i32;
        let indent_position = unsafe { document(c, f, 3, r.line) }?;
        let mut text = unsafe {
            invoke(
                c,
                f,
                4,
                0,
                Value {
                    integer: indent_position - start,
                    ..Value::default()
                },
            )
        }?
        .real as i32;
        let mut previous = r.line;
        while previous > r.line.wrapping_sub(20).max(0)
            && unsafe { document(c, f, 5, previous) }? != 0
        {
            previous -= 1;
        }
        if previous < r.line {
            text = 100000;
            let mut previous_indent = unsafe { document(c, f, 2, previous) }? as i32;
            let header = unsafe { document(c, f, 6, previous) }? & 0x2000 != 0;
            if header {
                previous_indent = previous_indent.wrapping_add(unsafe { int(c, f, 7, 0) }? as i32);
            }
            if unsafe { int(c, f, 0, 0) }? == 2 {
                if header {
                    indent = indent.max(previous_indent);
                }
            } else {
                indent = indent.max(previous_indent);
            }
        }
        let mut next = r.line;
        while next < r.line.wrapping_add(20).min(unsafe { int(c, f, 8, 0) }?)
            && unsafe { document(c, f, 5, next) }? != 0
        {
            next += 1;
        }
        if next > r.line {
            text = 100000;
            indent = indent.max(unsafe { document(c, f, 2, next) }? as i32);
        }
        let offset = r.visible & 1 != 0 && unsafe { int(c, f, 9, 0) }? & 1 != 0;
        let mut position = unsafe { int(c, f, 7, 0) }? as i32;
        while position < indent {
            let width = unsafe { get(c, f, 10, 0) }?.real;
            let x = (position as f64 * width).floor();
            if x < (text as f64) {
                let highlighted = unsafe { int(c, f, 11, 0) }? as f64 == x;
                unsafe {
                    invoke(
                        c,
                        f,
                        12,
                        0,
                        Value {
                            real: x + r.x as f64,
                            integer: highlighted as isize,
                            length: offset as usize,
                            rect: r.rect,
                            ..Value::default()
                        },
                    )
                }?;
            }
            position = position.wrapping_add(unsafe { int(c, f, 7, 0) }? as i32);
        }
    }
    Ok(())
}
unsafe fn arrow(c: *mut c_void, f: Call, rect: Rect, y: i32, width: f64) -> Result<(), ()> {
    let half = width / 2.0;
    let a = rect.left + 2.0;
    let b = rect.right - 1.0;
    let left = (if b < a { b } else { a }).round() + half;
    let b = rect.right.round() - 1.0 - half;
    let right = if left < b { b } else { left };
    let y = y as f64 + half;
    if right > left {
        unsafe {
            invoke(
                c,
                f,
                20,
                0,
                Value {
                    rect: Rect {
                        left,
                        top: y,
                        right,
                        bottom: y,
                    },
                    ..Value::default()
                },
            )
        }?;
    }
    if unsafe { int(c, f, 21, 0) }? == 0 {
        let mut difference = ((rect.bottom - rect.top) / 2.0).floor();
        let mut head = right - difference;
        if head <= rect.left {
            difference -= rect.left - head;
            head = rect.left;
        }
        let points = [
            Point {
                x: head,
                y: y - difference,
            },
            Point { x: right, y },
            Point {
                x: head,
                y: y + difference,
            },
        ];
        unsafe {
            invoke(
                c,
                f,
                22,
                0,
                Value {
                    data: points.as_ptr().cast_mut().cast(),
                    length: points.len(),
                    ..Value::default()
                },
            )
        }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_guides(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { guides(c, f, *request) }.is_ok()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_tab_arrow(
    c: *mut c_void,
    f: Call,
    rect: *const Rect,
    y: i32,
    width: f64,
) -> bool {
    unsafe { arrow(c, f, *rect, y, width) }.is_ok()
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_inverted_light(colour: u32) -> u32 {
    let r = colour & 255;
    let g = (colour >> 8) & 255;
    let b = (colour >> 16) & 255;
    let light = (r + g + b) / 3;
    if light == 0 {
        return 0xffffffff;
    }
    let inverted = 255 - light;
    (r * inverted / light).min(255)
        | ((g * inverted / light).min(255) << 8)
        | ((b * inverted / light).min(255) << 16)
        | 0xff000000
}
#[repr(C)]
struct GuideCopy {
    rect: Rect,
    from: Point,
    index: usize,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_guide_copy(
    start: f64,
    rect: *const Rect,
    highlight: bool,
    offset: bool,
    result: *mut GuideCopy,
) {
    unsafe {
        *result = GuideCopy {
            rect: Rect {
                left: start + 1.0,
                right: start + 2.0,
                ..*rect
            },
            from: Point {
                x: 0.0,
                y: if offset { 1.0 } else { 0.0 },
            },
            index: highlight as usize,
        }
    };
}
