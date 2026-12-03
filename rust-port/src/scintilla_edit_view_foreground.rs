//! Complete foreground segmentation, indicator/selection colours, glyph and whitespace drawing policy.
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
    origin: isize,
    visible: isize,
    x: i32,
    subline: i32,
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
unsafe fn field(c: *mut c_void, f: Call, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, 0, index) }?.integer)
}
unsafe fn metric(c: *mut c_void, f: Call, index: usize) -> Result<f64, ()> {
    Ok(unsafe { get(c, f, 0, index) }?.real)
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
            28,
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
#[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
unsafe fn draw(
    c: *mut c_void,
    f: Call,
    op: u32,
    index: usize,
    rect: Rect,
    y: f64,
    first: u32,
    second: u32,
) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            index,
            Value {
                rect,
                real: y,
                integer: first as isize,
                length: second as usize,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn visible(c: *mut c_void, f: Call, indentation: bool) -> Result<bool, ()> {
    Ok(unsafe { at(c, f, 26, indentation as isize) }?.integer != 0)
}
unsafe fn space_fore(c: *mut c_void, f: Call, default: u32) -> Result<u32, ()> {
    let colour = unsafe { get(c, f, 9, 1) }?;
    Ok(if colour.length != 0 {
        colour.integer as u32
    } else {
        default
    })
}
unsafe fn guides(
    c: *mut c_void,
    f: Call,
    interval: Rect,
    width: f64,
    x: i32,
    rect: Rect,
    offset: bool,
) -> Result<(), ()> {
    let epsilon = 0.0001_f32 as f64;
    let mut count = ((interval.left + epsilon) / width) as i32;
    while (count as f64) <= (interval.right - epsilon) / width {
        if count > 0 {
            let position = (count as f64 * width).floor();
            let highlight = unsafe { field(c, f, 13) }? as f64 == position;
            unsafe {
                invoke(
                    c,
                    f,
                    30,
                    0,
                    Value {
                        integer: highlight as isize,
                        length: offset as usize,
                        real: position + x as f64,
                        rect,
                        ..Value::default()
                    },
                )
            }?;
        }
        count = count.wrapping_add(1);
    }
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let selection_back = unsafe { field(c, f, 0) }? != 0;
    let whitespace_back = unsafe { field(c, f, 1) }? != 0 && r.flags & 1 == 0;
    let mut indentation = r.subline == 0;
    let first = unsafe { at(c, f, 1, r.first) }?.real;
    let offset = r.x as f64 - first;
    let indent = unsafe { get(c, f, 2, 0) }?.integer as f64 * unsafe { metric(c, f, 2) }?;
    let guide_offset = r.visible & 1 != 0 && unsafe { field(c, f, 3) }? & 1 != 0;
    let baseline = r.rect.top + unsafe { metric(c, f, 4) }?;
    let selection =
        (unsafe { field(c, f, 5) }? == 0 && selection_back) || unsafe { field(c, f, 6) }? != 0;
    unsafe {
        invoke(
            c,
            f,
            3,
            if selection { 3 } else { 2 },
            Value {
                integer: r.origin,
                real: first - r.x as f64,
                ..Value::default()
            },
        )
    }?;
    while unsafe { get(c, f, 4, 0) }?.integer != 0 {
        let segment = unsafe { get(c, f, 5, 0) }?;
        let start = segment.integer as i32;
        let length = segment.length as i32;
        let i = start.wrapping_add(length).wrapping_sub(1) as isize;
        let document = i.wrapping_add(r.origin);
        let span = unsafe {
            invoke(
                c,
                f,
                6,
                0,
                Value {
                    integer: start as isize,
                    length: start.wrapping_add(length) as usize,
                    ..Value::default()
                },
            )
        }?
        .rect;
        let rect = Rect {
            left: span.left + offset,
            right: span.right + offset,
            ..r.rect
        };
        if r.rect.right > rect.left && r.rect.left < rect.right {
            let style = unsafe { at(c, f, 7, i) }?;
            let mut fore = style.integer as u32;
            let hot = unsafe { at(c, f, 8, document) }?.integer != 0;
            if hot {
                let colour = unsafe { get(c, f, 9, 0) }?;
                if colour.length != 0 {
                    fore = colour.integer as u32;
                }
            }
            if unsafe { field(c, f, 7) }? != 0 {
                let view = unsafe { get(c, f, 10, 0) }?;
                let pointers = view.data.cast::<*const c_void>();
                for index in 0..view.length {
                    unsafe {
                        invoke(
                            c,
                            f,
                            11,
                            0,
                            Value {
                                data: (*pointers.add(index)).cast_mut(),
                                ..Value::default()
                            },
                        )
                    }?;
                    let value = unsafe { at(c, f, 12, (start as isize).wrapping_add(r.origin)) }?
                        .integer as i32;
                    if value != 0 {
                        unsafe { get(c, f, 13, 0) }?;
                        let mut hover = false;
                        if unsafe { get(c, f, 14, 0) }?.integer != 0 {
                            let run =
                                unsafe { at(c, f, 15, (start as isize).wrapping_add(r.origin)) }?;
                            let position = unsafe { field(c, f, 8) }?;
                            hover = position >= run.integer && position < run.length as isize;
                        }
                        if hover {
                            let kind = unsafe { get(c, f, 16, 0) }?.integer;
                            if kind == 17 || kind == 23 {
                                fore = unsafe { get(c, f, 17, 0) }?.integer as u32;
                            }
                        } else if unsafe { get(c, f, 18, 0) }?.integer == 17 {
                            if unsafe { get(c, f, 19, 0) }?.integer & 1 != 0 {
                                fore = value as u32 & 0xffffff | 0xff000000;
                            } else {
                                fore = unsafe { get(c, f, 20, 0) }?.integer as u32;
                            }
                        }
                    }
                }
            }
            let mut selected = if unsafe { field(c, f, 9) }? != 0 {
                unsafe { at(c, f, 21, document) }?.integer
            } else {
                0
            };
            if unsafe { field(c, f, 10) }? & 0x20 != 0 && selected == 1 {
                selected = unsafe { at(c, f, 22, document) }?.integer;
            }
            let colour = unsafe { at(c, f, 23, selected) }?;
            if colour.length != 0 {
                fore = colour.integer as u32;
            }
            let mut back = unsafe {
                invoke(
                    c,
                    f,
                    24,
                    i as usize,
                    Value {
                        integer: selected,
                        length: hot as usize,
                        ..Value::default()
                    },
                )
            }?
            .integer as u32;
            if segment.real != 0.0 {
                if unsafe { get(c, f, 25, i as usize) }?.integer == b'\t' as isize
                    && unsafe { field(c, f, 11) }? != 2
                {
                    if unsafe { field(c, f, 5) }? == 0 {
                        if whitespace_back && unsafe { visible(c, f, indentation) }? {
                            back = unsafe { get(c, f, 27, 0) }?.integer as u32 | 0xff000000;
                        }
                        unsafe { fill(c, f, rect, back) }?;
                    }
                    if indentation && unsafe { field(c, f, 12) }? == 1 {
                        let span = unsafe { get(c, f, 29, i as usize) }?.rect;
                        unsafe { guides(c, f, span, indent, r.x, rect, guide_offset) }?;
                    }
                    if unsafe { field(c, f, 14) }? != 0 && unsafe { visible(c, f, indentation) }? {
                        let tab = Rect {
                            left: rect.left + 1.0,
                            top: rect.top + unsafe { field(c, f, 15) }? as f64,
                            right: rect.right - 1.0,
                            bottom: rect.bottom - unsafe { metric(c, f, 16) }?,
                        };
                        let middle =
                            (rect.top as i32).wrapping_add((unsafe { field(c, f, 3) }? as i32) / 2);
                        let colour = unsafe { space_fore(c, f, fore) }?;
                        let custom = unsafe { get(c, f, 31, 0) }?.integer != 0;
                        unsafe {
                            draw(
                                c,
                                f,
                                if custom { 33 } else { 32 },
                                middle as usize,
                                tab,
                                0.0,
                                colour,
                                0,
                            )
                        }?;
                    }
                } else {
                    indentation = false;
                    if unsafe { field(c, f, 17) }? >= 32 {
                        unsafe { draw(c, f, 34, 0, rect, baseline, back, fore) }?;
                    } else {
                        let representation = unsafe { get(c, f, 35, 0) }?;
                        if representation.integer & 0x10 != 0 {
                            fore = representation.length as u32;
                        }
                        if representation.integer & 1 != 0 {
                            let one = unsafe { field(c, f, 5) }? == 0;
                            unsafe { draw(c, f, 36, one as usize, rect, baseline, back, fore) }?;
                        } else {
                            unsafe { draw(c, f, 37, 0, rect, baseline, fore, 0) }?;
                        }
                    }
                }
            } else {
                if unsafe { field(c, f, 18) }? != 0 {
                    unsafe { get(c, f, 38, 0) }?;
                    let phase = unsafe { field(c, f, 5) }?;
                    unsafe {
                        draw(
                            c,
                            f,
                            if phase != 0 { 40 } else { 41 },
                            0,
                            rect,
                            baseline,
                            fore,
                            back,
                        )
                    }?;
                } else if unsafe { field(c, f, 19) }? != 0 {
                    unsafe { get(c, f, 39, 0) }?;
                    let phase = unsafe { field(c, f, 5) }?;
                    unsafe {
                        draw(
                            c,
                            f,
                            if phase != 0 { 42 } else { 43 },
                            0,
                            rect,
                            baseline,
                            fore,
                            back,
                        )
                    }?;
                }
                if unsafe { field(c, f, 14) }? != 0
                    || (indentation && unsafe { field(c, f, 12) }? != 0)
                {
                    for position in 0..length {
                        let byte = start.wrapping_add(position);
                        if unsafe { get(c, f, 25, byte as usize) }?.integer == b' ' as isize {
                            if unsafe { field(c, f, 14) }? != 0
                                && unsafe { visible(c, f, indentation) }?
                            {
                                let span = unsafe { get(c, f, 29, byte as usize) }?.rect;
                                let span = Rect {
                                    left: span.left + offset,
                                    right: span.right + offset,
                                    ..span
                                };
                                let middle = (span.left + span.right) / 2.0;
                                if unsafe { field(c, f, 5) }? == 0 && whitespace_back {
                                    back = unsafe { get(c, f, 27, 0) }?.integer as u32 | 0xff000000;
                                    unsafe {
                                        fill(
                                            c,
                                            f,
                                            Rect {
                                                left: span.left,
                                                right: span.right,
                                                ..r.rect
                                            },
                                            back,
                                        )
                                    }?;
                                }
                                let half = (unsafe { field(c, f, 20) }? as i32) / 2;
                                let left = middle - half as f64;
                                let top =
                                    rect.top + ((unsafe { field(c, f, 3) }? as i32) / 2) as f64;
                                let dot = Rect {
                                    left,
                                    top,
                                    right: left + unsafe { field(c, f, 20) }? as f64,
                                    bottom: top + unsafe { field(c, f, 20) }? as f64,
                                };
                                let colour = unsafe { space_fore(c, f, fore) }?;
                                unsafe { fill(c, f, dot, colour) }?;
                            }
                            if indentation && unsafe { field(c, f, 12) }? == 1 {
                                let span = unsafe { get(c, f, 29, byte as usize) }?.rect;
                                unsafe { guides(c, f, span, indent, r.x, rect, guide_offset) }?;
                            }
                        } else {
                            indentation = false;
                        }
                    }
                }
            }
            if (hot && unsafe { field(c, f, 21) }? != 0) || unsafe { field(c, f, 22) }? != 0 {
                let underline = Rect {
                    top: baseline + 1.0,
                    bottom: baseline + 2.0,
                    ..rect
                };
                let mut colour = fore;
                if hot && unsafe { field(c, f, 21) }? != 0 {
                    let hotspot = unsafe { get(c, f, 9, 0) }?;
                    if hotspot.length != 0 {
                        colour = hotspot.integer as u32;
                    }
                }
                unsafe { fill(c, f, underline, colour) }?;
            }
        } else if rect.left > r.rect.right {
            break;
        }
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_foreground(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}

type ResourceCall = unsafe extern "C" fn(*mut c_void, u32);

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_drop_graphics(context: *mut c_void, call: ResourceCall) {
    for resource in 0..4 {
        unsafe { call(context, resource) };
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_invalidate_singles() -> i32 {
    0
}
