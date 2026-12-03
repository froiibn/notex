//! Editor text/background segmentation and curses-selection boundary decisions.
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
    position: isize,
    x: i32,
    subline: i32,
    flags: u32,
    background: u32,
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
unsafe fn integer(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, index) }?.integer)
}
fn interval(rect: Rect, left: f64, right: f64) -> Rect {
    let left = if rect.left < left { left } else { rect.left };
    let right = if right < rect.right {
        right
    } else {
        rect.right
    };
    Rect {
        left,
        right: if right >= left { right } else { left },
        ..rect
    }
}
unsafe fn fill(c: *mut c_void, f: Call, rect: Rect, colour: isize) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            16,
            0,
            Value {
                integer: colour,
                rect,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn curses(c: *mut c_void, f: Call, position: isize) -> Result<i32, ()> {
    unsafe { get(c, f, 30, 0) }?;
    let caret = unsafe { get(c, f, 31, 0) }?;
    let anchor = unsafe { get(c, f, 32, 0) }?;
    let at_start = (caret.integer, caret.length as isize)
        < (anchor.integer, anchor.length as isize)
        && unsafe { integer(c, f, 31, 0) }? == position;
    let caret = unsafe { get(c, f, 31, 0) }?;
    let anchor = unsafe { get(c, f, 32, 0) }?;
    let at_end = if (caret.integer, caret.length as isize)
        > (anchor.integer, anchor.length as isize)
        && unsafe { integer(c, f, 33, 0) }? != 0
    {
        let caret = unsafe { integer(c, f, 31, 0) }?;
        unsafe {
            invoke(
                c,
                f,
                34,
                0,
                Value {
                    integer: caret.wrapping_sub(1),
                    ..Value::default()
                },
            )
        }?
        .integer
            == position
    } else {
        false
    };
    Ok(if at_start || at_end { 0 } else { 1 })
}
unsafe fn background(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let selection = unsafe { integer(c, f, 0, 0) }? != 0;
    let mut indentation = r.subline == 0;
    let subline = unsafe {
        invoke(
            c,
            f,
            1,
            0,
            Value {
                integer: r.first,
                ..Value::default()
            },
        )
    }?
    .real;
    let offset = r.x as f64 - subline;
    unsafe {
        invoke(
            c,
            f,
            2,
            selection as usize,
            Value {
                integer: r.position,
                real: subline - r.x as f64,
                ..Value::default()
            },
        )
    }?;
    let whitespace = unsafe { integer(c, f, 3, 0) }? != 0 && r.flags & 1 == 0;
    while unsafe { integer(c, f, 4, 0) }? != 0 {
        let segment = unsafe { get(c, f, 5, 0) }?;
        let start = segment.integer as i32;
        let length = segment.length as i32;
        let end = start.wrapping_add(length);
        let i = end.wrapping_sub(1);
        let document = (i as isize).wrapping_add(r.position);
        let span = unsafe {
            invoke(
                c,
                f,
                6,
                0,
                Value {
                    integer: start as isize,
                    length: end as usize,
                    ..Value::default()
                },
            )
        }?;
        let left = span.rect.left + offset;
        let right = span.rect.right + offset;
        if right - left > 0.0 && r.rect.right > left && r.rect.left < right {
            let rect = interval(r.rect, left, right);
            let mut selected = if unsafe { integer(c, f, 7, 0) }? != 0 {
                unsafe {
                    invoke(
                        c,
                        f,
                        8,
                        0,
                        Value {
                            integer: document,
                            ..Value::default()
                        },
                    )
                }?
                .integer as i32
            } else {
                0
            };
            if unsafe { integer(c, f, 9, 0) }? & 0x20 != 0 && selected == 1 {
                selected = unsafe { curses(c, f, document) }?;
            }
            let hot = unsafe {
                invoke(
                    c,
                    f,
                    10,
                    0,
                    Value {
                        integer: document,
                        ..Value::default()
                    },
                )
            }?
            .integer;
            let mut back = unsafe {
                invoke(
                    c,
                    f,
                    11,
                    i as usize,
                    Value {
                        integer: selected as isize,
                        length: hot as usize,
                        ..Value::default()
                    },
                )
            }?
            .integer;
            let represented = segment.real != 0.0;
            if represented {
                if unsafe { integer(c, f, 12, i as usize) }? == b'\t' as isize
                    && unsafe { integer(c, f, 13, 0) }? != 2
                {
                    if whitespace
                        && unsafe {
                            invoke(
                                c,
                                f,
                                14,
                                0,
                                Value {
                                    integer: indentation as isize,
                                    ..Value::default()
                                },
                            )
                        }?
                        .integer
                            != 0
                    {
                        back = unsafe { integer(c, f, 15, 0) }? as u32 as isize | 0xff000000;
                    }
                } else {
                    indentation = false;
                }
            }
            unsafe { fill(c, f, rect, back) }?;
            if !represented && unsafe { integer(c, f, 17, 0) }? != 0 {
                let mut position = 0i32;
                while position <= i.wrapping_sub(start) {
                    let mut spaces = 0i32;
                    while spaces <= i.wrapping_sub(start).wrapping_sub(position)
                        && unsafe {
                            integer(
                                c,
                                f,
                                12,
                                position.wrapping_add(start).wrapping_add(spaces) as usize,
                            )
                        }? == b' ' as isize
                    {
                        spaces += 1;
                    }
                    if spaces != 0 {
                        if whitespace
                            && unsafe {
                                invoke(
                                    c,
                                    f,
                                    14,
                                    0,
                                    Value {
                                        integer: indentation as isize,
                                        ..Value::default()
                                    },
                                )
                            }?
                            .integer
                                != 0
                        {
                            let span = unsafe {
                                invoke(
                                    c,
                                    f,
                                    6,
                                    0,
                                    Value {
                                        integer: position.wrapping_add(start) as isize,
                                        length: position.wrapping_add(start).wrapping_add(spaces)
                                            as usize,
                                        ..Value::default()
                                    },
                                )
                            }?;
                            let rect =
                                interval(r.rect, span.rect.left + offset, span.rect.right + offset);
                            let colour =
                                unsafe { integer(c, f, 15, 0) }? as u32 as isize | 0xff000000;
                            unsafe { fill(c, f, rect, colour) }?;
                        }
                        position = position.wrapping_add(spaces);
                    } else {
                        indentation = false;
                        position += 1;
                    }
                }
            }
        } else if left > r.rect.right {
            break;
        }
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_background(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { background(c, f, *request) }.is_ok()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_curses_selection(
    c: *mut c_void,
    f: Call,
    position: isize,
    result: *mut i32,
) -> bool {
    match unsafe { curses(c, f, position) } {
        Ok(value) => {
            unsafe { *result = value };
            true
        }
        Err(()) => false,
    }
}
