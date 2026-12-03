//! Selection/edge/hotspot background policy and control-text/remainder painting.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
impl Rect {
    fn empty(self) -> bool {
        self.bottom - self.top <= 0.0 || self.right - self.left <= 0.0
    }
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
    position: isize,
    line: isize,
    left: f64,
    selection: i32,
    style: i32,
    subline: i32,
    flags: u32,
    background: u32,
    pad: u32,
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
unsafe fn selection(
    c: *mut c_void,
    f: Call,
    selected: i32,
    foreground: bool,
) -> Result<Option<u32>, ()> {
    if selected == 0 {
        return Ok(if foreground { None } else { Some(0xf0fe00ff) });
    }
    let mut element = if foreground { 5 } else { 0 };
    if selected == 2 {
        element += 1;
    }
    if unsafe { integer(c, f, 0, 0) }? == 0 {
        element = if foreground { 7 } else { 2 };
    }
    if unsafe { integer(c, f, 1, 0) }? == 0 {
        if selected == 2 {
            let inactive = unsafe { get(c, f, 2, if foreground { 8 } else { 3 }) }?;
            if inactive.length != 0 {
                return Ok(Some(inactive.integer as u32));
            }
        }
        if foreground {
            element = 9;
        } else {
            let inactive = unsafe { get(c, f, 2, 4) }?;
            if inactive.length != 0 {
                return Ok(Some(inactive.integer as u32));
            }
        }
    }
    let colour = unsafe { get(c, f, 2, element) }?;
    Ok(if colour.length != 0 {
        Some(colour.integer as u32)
    } else if foreground {
        None
    } else {
        Some(0xf0fe00ff)
    })
}
unsafe fn fill(c: *mut c_void, f: Call, rect: Rect, colour: u32) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            22,
            0,
            Value {
                integer: colour as isize,
                rect,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, op: u32, r: Request) -> Result<Option<u32>, ()> {
    match op {
        0 | 1 => unsafe { selection(c, f, r.selection, op == 1) },
        2 => {
            if r.selection != 0 && unsafe { integer(c, f, 3, 0) }? == 0 {
                return Ok(Some(
                    unsafe { selection(c, f, r.selection, false) }?.unwrap() | 0xff000000,
                ));
            }
            if unsafe { integer(c, f, 4, 0) }? == 2
                && r.position >= unsafe { integer(c, f, 5, 0) }?
                && r.position < unsafe { integer(c, f, 6, 0) }?
            {
                return Ok(Some(unsafe { integer(c, f, 7, 0) }? as u32));
            }
            if r.flags & 2 != 0 {
                let hot = unsafe { get(c, f, 2, 10) }?;
                if hot.length != 0 {
                    return Ok(Some(hot.integer as u32 | 0xff000000));
                }
            }
            if r.flags & 1 != 0 && r.style != 34 && r.style != 35 {
                return Ok(Some(r.background));
            }
            Ok(Some(unsafe { integer(c, f, 8, r.style as usize) }? as u32))
        }
        3 => {
            if r.rect.empty() {
                return Ok(None);
            }
            if r.flags & 4 != 0 {
                unsafe { fill(c, f, r.rect, r.background) }?;
            }
            let capital = unsafe { get(c, f, 20, 0) }?.real.ceil() as i32;
            let ascent = unsafe { get(c, f, 21, 0) }?.real;
            let mut control = Rect {
                left: r.rect.left + 1.0,
                top: r.rect.top + ascent - capital as f64,
                bottom: r.rect.top + ascent + 1.0,
                ..r.rect
            };
            let middle = Rect {
                top: control.top + 1.0,
                bottom: control.bottom - 1.0,
                ..control
            };
            unsafe { fill(c, f, middle, r.style as u32) }?;
            control.left += 1.0;
            control.right -= 1.0;
            let y = r.rect.top + unsafe { get(c, f, 21, 0) }?.real;
            unsafe {
                invoke(
                    c,
                    f,
                    23,
                    0,
                    Value {
                        integer: r.background as isize,
                        length: r.style as u32 as usize,
                        rect: control,
                        real: y,
                        ..Value::default()
                    },
                )
            }?;
            Ok(None)
        }
        4 => {
            if r.rect.empty() {
                return Ok(None);
            }
            let mut selected = 0;
            if unsafe { integer(c, f, 9, 0) }? != 0
                && r.subline as isize == unsafe { integer(c, f, 10, 0) }? - 1
            {
                selected = unsafe {
                    invoke(
                        c,
                        f,
                        11,
                        0,
                        Value {
                            integer: r.line,
                            ..Value::default()
                        },
                    )
                }?
                .integer as i32;
            }
            let draw = selected != 0
                && unsafe { integer(c, f, 12, 0) }? != 0
                && r.line < unsafe { integer(c, f, 13, 0) }? - 1;
            let left = if r.left < r.rect.left {
                r.rect.left
            } else if r.rect.right < r.left {
                r.rect.right
            } else {
                r.left
            };
            let rect = Rect { left, ..r.rect };
            let back = if draw {
                unsafe { selection(c, f, selected, false) }?.unwrap()
            } else {
                0
            };
            let mut base = unsafe { integer(c, f, 8, 32) }? as u32;
            if draw && unsafe { integer(c, f, 3, 0) }? == 0 {
                base = back;
            } else {
                let mark = unsafe {
                    invoke(
                        c,
                        f,
                        14,
                        0,
                        Value {
                            integer: r.line,
                            ..Value::default()
                        },
                    )
                }?
                .integer;
                let background = unsafe {
                    invoke(
                        c,
                        f,
                        15,
                        0,
                        Value {
                            integer: mark,
                            ..Value::default()
                        },
                    )
                }?;
                if background.length != 0 {
                    base = background.integer as u32;
                } else {
                    let style = unsafe { integer(c, f, 16, 0) }?;
                    if unsafe { integer(c, f, 17, style as usize) }? != 0 {
                        let style = unsafe { integer(c, f, 16, 0) }?;
                        base = unsafe { integer(c, f, 8, style as usize) }? as u32;
                    }
                }
            }
            unsafe { fill(c, f, rect, base | 0xff000000) }?;
            if draw && unsafe { integer(c, f, 3, 0) }? != 0 {
                unsafe { fill(c, f, rect, back) }?;
            }
            Ok(None)
        }
        _ => Err(()),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_fill(
    c: *mut c_void,
    f: Call,
    op: u32,
    request: *const Request,
    result: *mut Value,
) -> bool {
    match unsafe { run(c, f, op, *request) } {
        Ok(value) => {
            unsafe {
                (*result).integer = value.unwrap_or(0) as isize;
                (*result).length = value.is_some() as usize
            };
            true
        }
        Err(()) => false,
    }
}
