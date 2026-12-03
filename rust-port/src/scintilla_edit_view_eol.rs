//! EOL/virtual-space selections, representations, alpha composition and wrap-marker painting.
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
    sub_start: f64,
    background: u32,
    flags: u32,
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
unsafe fn real(c: *mut c_void, f: Call, op: u32) -> Result<f64, ()> {
    Ok(unsafe { get(c, f, op, 0) }?.real)
}
unsafe fn at(c: *mut c_void, f: Call, op: u32, position: isize) -> Result<Value, ()> {
    unsafe {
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
    }
}
unsafe fn fill(c: *mut c_void, f: Call, rect: Rect, colour: u32) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            10,
            0,
            Value {
                rect,
                integer: colour as isize,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
fn mixed(base: u32, over: u32) -> u32 {
    let ratio = ((over >> 24) as f32 / 255.0f32) as f64;
    let mut result = 0;
    for shift in [0, 8, 16, 24] {
        let first = ((base >> shift) & 255) as i32;
        let next = ((over >> shift) & 255) as i32;
        let channel = (first as f64 + ratio * (next - first) as f64) as u32;
        result |= channel << shift;
    }
    result
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let origin = unsafe { int(c, f, 0, 0) }?;
    let last = r.subline as isize == unsafe { int(c, f, 1, 0) }? - 1;
    let spaces = if last { unsafe { int(c, f, 2, 0) }? } else { 0 };
    let space_width = if last { unsafe { real(c, f, 3) }? } else { 0.0 };
    let virtual_width = spaces as f64 * space_width;
    let end = unsafe { at(c, f, 4, r.end) }?.real - r.sub_start;
    if virtual_width > 0.0 {
        let rect = Rect {
            left: end + r.x as f64,
            right: end + r.x as f64 + virtual_width,
            ..r.rect
        };
        let last_back = unsafe { get(c, f, 5, 0) }?.integer as u32;
        let back = if r.flags & 1 != 0 {
            r.background
        } else {
            last_back
        };
        unsafe { fill(c, f, rect, back) }?;
        if unsafe { int(c, f, 6, 0) }? != 0 && unsafe { int(c, f, 7, 0) }? == 0 {
            let end = origin.wrapping_add(unsafe { int(c, f, 8, 0) }?);
            unsafe {
                invoke(
                    c,
                    f,
                    9,
                    0,
                    Value {
                        integer: end,
                        length: spaces as usize,
                        ..Value::default()
                    },
                )
            }?;
            let mut range = 0usize;
            while range < unsafe { get(c, f, 11, 0) }?.length {
                if unsafe { int(c, f, 12, range) }? != 0 {
                    let begin = unsafe { get(c, f, 13, 0) }?;
                    let finish = unsafe { get(c, f, 13, 1) }?;
                    let mut left = r.x as f64
                        + unsafe { at(c, f, 4, begin.integer.wrapping_sub(origin)) }?.real
                        - r.sub_start
                        + begin.length as isize as f64 * space_width;
                    let mut right = r.x as f64
                        + unsafe { at(c, f, 4, finish.integer.wrapping_sub(origin)) }?.real
                        - r.sub_start
                        + finish.length as isize as f64 * space_width;
                    left = if left > r.rect.left {
                        left
                    } else {
                        r.rect.left
                    };
                    right = if right < r.rect.right {
                        right
                    } else {
                        r.rect.right
                    };
                    let selected = unsafe { int(c, f, 14, range) }?;
                    let colour = unsafe { at(c, f, 15, selected) }?.integer as u32 | 0xff000000;
                    unsafe {
                        fill(
                            c,
                            f,
                            Rect {
                                left,
                                right,
                                ..r.rect
                            },
                            colour,
                        )
                    }?;
                }
                range += 1;
            }
        }
    }
    let selected = if unsafe { int(c, f, 6, 0) }? != 0 && last {
        unsafe { int(c, f, 16, 0) }?
    } else {
        0
    };
    let last_line = r.line >= unsafe { int(c, f, 17, 0) }? - 1;
    let draw = selected != 0 && !last_line;
    let selected_back = unsafe { at(c, f, 15, selected) }?.integer as u32;
    let mut blobs = 0.0;
    if last {
        let mut position = unsafe { int(c, f, 8, 0) }? as i32;
        while (position as isize) < unsafe { int(c, f, 18, 0) }? {
            let style = unsafe { int(c, f, 19, position as usize) }?;
            let selection = unsafe { at(c, f, 20, selected) }?;
            let mut fore = if selection.length != 0 {
                selection.integer as u32
            } else {
                unsafe { int(c, f, 21, style as usize) }? as u32
            };
            let rest = unsafe { at(c, f, 22, position as isize) }?.length;
            let represented = unsafe { int(c, f, 23, 0) }? != 0;
            let width = if represented { rest as i32 } else { 1 };
            let represented = if represented {
                true
            } else {
                unsafe { int(c, f, 23, 1) }? != 0
            };
            let mut appearance = 1u32;
            if represented {
                let representation = unsafe { get(c, f, 24, 0) }?;
                appearance = representation.integer as u32;
                if appearance & 0x10 != 0 {
                    fore = representation.length as u32;
                }
            } else {
                let byte = unsafe { int(c, f, 25, 0) }?;
                unsafe { at(c, f, if byte < 128 { 26 } else { 27 }, byte) }?;
            }
            let span = unsafe {
                invoke(
                    c,
                    f,
                    28,
                    0,
                    Value {
                        integer: position as isize,
                        length: position.wrapping_add(width) as usize,
                        ..Value::default()
                    },
                )
            }?
            .rect;
            let offset = r.x as f64 - r.sub_start + virtual_width;
            let rect = Rect {
                left: span.left + offset,
                right: span.right + offset,
                ..r.rect
            };
            blobs += rect.right - rect.left;
            let back = unsafe {
                invoke(
                    c,
                    f,
                    29,
                    position as usize,
                    Value {
                        integer: selected,
                        length: style as usize,
                        ..Value::default()
                    },
                )
            }?
            .integer as u32;
            let base = if draw && unsafe { int(c, f, 7, 0) }? == 0 {
                selected_back | 0xff000000
            } else {
                back
            };
            unsafe { fill(c, f, rect, base) }?;
            let mut text_back = back;
            if draw && unsafe { int(c, f, 7, 0) }? == 1 {
                unsafe { fill(c, f, rect, selected_back) }?;
                text_back = mixed(back, selected_back);
            }
            if appearance & 1 != 0 {
                let one = unsafe { int(c, f, 30, 0) }? == 0;
                unsafe {
                    invoke(
                        c,
                        f,
                        31,
                        one as usize,
                        Value {
                            integer: text_back as isize,
                            length: fore as usize,
                            rect,
                            ..Value::default()
                        },
                    )
                }?;
            } else {
                unsafe {
                    invoke(
                        c,
                        f,
                        32,
                        0,
                        Value {
                            integer: fore as isize,
                            rect,
                            ..Value::default()
                        },
                    )
                }?;
            }
            if draw && unsafe { int(c, f, 7, 0) }? == 2 {
                unsafe { fill(c, f, rect, selected_back) }?;
            }
            position = position.wrapping_add(width);
        }
    }
    let left = end + r.x as f64 + virtual_width + blobs;
    let rect = Rect {
        left,
        right: left + unsafe { real(c, f, 33) }?,
        ..r.rect
    };
    let mut base = unsafe { int(c, f, 34, 32) }? as u32;
    if draw && unsafe { int(c, f, 7, 0) }? == 0 {
        base = selected_back;
    } else if r.flags & 1 != 0 {
        base = r.background;
    } else {
        let style = unsafe { get(c, f, 5, 0) }?;
        if style.length != 0 {
            base = style.integer as u32;
        }
    }
    unsafe { fill(c, f, rect, base | 0xff000000) }?;
    if draw && unsafe { int(c, f, 7, 0) }? != 0 {
        unsafe { fill(c, f, rect, selected_back) }?;
    }
    let annotation = unsafe { int(c, f, 35, 0) }? != 0 && unsafe { int(c, f, 36, 0) }? != 0;
    let remainder = !last || (unsafe { int(c, f, 37, 0) }? == 0 && !annotation);
    if remainder {
        unsafe {
            invoke(
                c,
                f,
                38,
                0,
                Value {
                    real: rect.right,
                    ..Value::default()
                },
            )
        }?;
    }
    let mut mark = false;
    if (r.subline.wrapping_add(1) as isize) < unsafe { int(c, f, 1, 0) }? {
        if unsafe { int(c, f, 39, 0) }? & 1 != 0 {
            mark = unsafe { at(c, f, 40, r.subline.wrapping_add(1) as isize) }?.integer != 0;
        }
        if unsafe { int(c, f, 41, 0) }? != 0 {
            let arguments = unsafe { get(c, f, 42, 0) }?;
            let candidate = r.rect.right - arguments.real;
            let left = if r.rect.left < candidate {
                candidate
            } else {
                r.rect.left
            };
            let rect = Rect { left, ..r.rect };
            unsafe { fill(c, f, rect, arguments.integer as u32 | 0xff000000) }?;
        }
    }
    if mark {
        let maximum = r.rect.right - unsafe { real(c, f, 33) }?;
        let rect = if unsafe { int(c, f, 43, 0) }? & 1 != 0 {
            let candidate = end + r.x as f64 + virtual_width;
            let left = if maximum < candidate {
                maximum
            } else {
                candidate
            };
            Rect {
                left,
                right: left + unsafe { real(c, f, 33) }?,
                ..r.rect
            }
        } else {
            Rect {
                left: maximum,
                right: r.rect.right,
                ..r.rect
            }
        };
        let custom = unsafe { int(c, f, 44, 0) }? != 0;
        let colour = unsafe { int(c, f, 45, 0) }?;
        unsafe {
            invoke(
                c,
                f,
                if custom { 47 } else { 46 },
                0,
                Value {
                    rect,
                    integer: colour,
                    ..Value::default()
                },
            )
        }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_eol(c: *mut c_void, f: Call, request: *const Request) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
