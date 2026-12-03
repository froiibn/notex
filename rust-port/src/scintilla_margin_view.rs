//! Margin rendering orchestration. Native adapters own surfaces and documents.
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
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(
    context: *mut c_void,
    call: Call,
    operation: u32,
    index: usize,
    mut value: Value,
) -> Result<Value, ()> {
    if unsafe { call(context, operation, index, &mut value) } {
        Ok(value)
    } else {
        Err(())
    }
}
unsafe fn get(
    context: *mut c_void,
    call: Call,
    operation: u32,
    argument: isize,
) -> Result<Value, ()> {
    unsafe {
        invoke(
            context,
            call,
            operation,
            0,
            Value {
                integer: argument,
                ..Value::default()
            },
        )
    }
}
unsafe fn index(
    context: *mut c_void,
    call: Call,
    operation: u32,
    argument: usize,
) -> Result<Value, ()> {
    unsafe { invoke(context, call, operation, argument, Value::default()) }
}
fn level(value: i32) -> i32 {
    value & 0xfff
}
fn whitespace(value: i32) -> bool {
    value & 0x1000 != 0
}
fn header(value: i32) -> bool {
    value & 0x2000 != 0
}
fn bit(index: i32) -> i32 {
    (1_u32 << index) as i32
}
fn tail(next: i32) -> i32 {
    if next > 0x400 { 27 } else { 28 }
}
#[unsafe(no_mangle)]
extern "C" fn notex_margin_folding_mark(
    current: i32,
    next: i32,
    first: bool,
    last: bool,
    expanded: bool,
    white: bool,
    open_mid: i32,
    end: i32,
) -> i32 {
    let (number, next_number) = (level(current), level(next));
    if header(current) {
        if first {
            if number < next_number {
                return bit(if number == 0x400 {
                    if expanded { 31 } else { 30 }
                } else if expanded {
                    open_mid
                } else {
                    end
                });
            } else if number > 0x400 {
                return bit(29);
            }
        } else if number < next_number {
            if expanded || number > 0x400 {
                return bit(29);
            }
        } else if number > 0x400 {
            return bit(29);
        }
    } else if whitespace(current) {
        if white {
            return bit(if whitespace(next) {
                29
            } else {
                tail(next_number)
            });
        } else if number > 0x400 {
            return bit(if next_number < number {
                tail(next_number)
            } else {
                29
            });
        }
    } else if number > 0x400 {
        if next_number < number {
            return bit(if whitespace(next) || !last {
                29
            } else {
                tail(next_number)
            });
        }
        return bit(29);
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn notex_margin_highlight_part(
    flags: u32,
    first: bool,
    head_tail: bool,
    expanded: bool,
) -> i32 {
    if flags & 1 != 0 {
        if flags & 2 != 0 {
            return 2;
        }
        if flags & 4 != 0 {
            if first {
                return if head_tail { 4 } else { 1 };
            }
            if expanded || head_tail {
                return 2;
            }
        } else if flags & 8 != 0 {
            return 3;
        }
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn notex_highlight_delimiter(
    operation: u32,
    enabled: bool,
    begin: isize,
    end: isize,
    before: isize,
    after: isize,
    line: isize,
) -> bool {
    match operation {
        0 => enabled && (line <= before || line >= after),
        1 => enabled && begin != -1 && begin <= line && line <= end,
        2 => begin == line && line < end,
        3 => begin != -1 && begin < line && line < end,
        4 => begin != -1 && begin < line && line == end,
        _ => false,
    }
}
unsafe fn folding(context: *mut c_void, call: Call) -> Result<bool, ()> {
    Ok(unsafe { get(context, call, 3, 0)? }.integer as i32 & 0xfe000000_u32 as i32 != 0)
}
unsafe fn fill(context: *mut c_void, call: Call, rect: Rect, color: isize) -> Result<(), ()> {
    unsafe {
        invoke(
            context,
            call,
            33,
            0,
            Value {
                integer: color,
                rect,
                ..Value::default()
            },
        )?
    };
    Ok(())
}

unsafe fn paint_one(context: *mut c_void, call: Call, rc: Rect, one: Rect) -> Result<(), ()> {
    let origin = unsafe { get(context, call, 0, 0)? };
    let height = unsafe { get(context, call, 2, 0)? }.integer;
    if height == 0 {
        return Err(());
    }
    let start = ((one.top + origin.real) as isize)
        .checked_div(height)
        .ok_or(())?;
    let mut visible = unsafe { get(context, call, 1, 0)? }
        .integer
        .wrapping_add(start);
    let mut y =
        start.wrapping_mul(unsafe { get(context, call, 2, 0)? }.integer) as f64 - origin.real;
    let mut need_white = false;
    if unsafe { folding(context, call)? } {
        let document = unsafe { get(context, call, 5, visible)? }.integer;
        let current = unsafe { get(context, call, 6, document)? }.integer as i32;
        if whitespace(current) {
            let mut back = unsafe { get(context, call, 5, visible)? }.integer;
            let mut previous = current;
            while back > 0 && whitespace(previous) {
                back -= 1;
                previous = unsafe { get(context, call, 6, back)? }.integer as i32;
            }
            if !header(previous) && level(current) < level(previous) {
                need_white = true;
            }
        }
    }
    let open_mid = if unsafe { index(context, call, 14, 26)? }.integer == 5 {
        31
    } else {
        26
    };
    let end = if unsafe { index(context, call, 14, 25)? }.integer == 5 {
        30
    } else {
        25
    };
    loop {
        if visible >= unsafe { get(context, call, 7, 0)? }.integer || y >= rc.bottom {
            break;
        }
        unsafe {
            get(context, call, 58, visible)?;
        }
        let document = unsafe { get(context, call, 5, visible)? }.integer;
        unsafe {
            get(context, call, 59, document)?;
        }
        let first_visible = unsafe { get(context, call, 9, document)? }.integer;
        let last_visible = unsafe { get(context, call, 10, document)? }.integer;
        let first = visible == first_visible;
        let last = visible == last_visible;
        let mut marks = unsafe { get(context, call, 11, document)? }.integer as i32;
        if !first {
            marks &= unsafe { get(context, call, 12, 0)? }.integer as i32;
        }
        let (mut head_tail, mut expanded) = (false, false);
        if unsafe { folding(context, call)? } {
            let current = unsafe { get(context, call, 6, document)? }.integer as i32;
            let next = unsafe { get(context, call, 6, document.wrapping_add(1))? }.integer as i32;
            expanded = unsafe { get(context, call, 13, document)? }.integer != 0;
            marks |= notex_margin_folding_mark(
                current, next, first, last, expanded, need_white, open_mid, end,
            );
            if header(current) {
                need_white = false;
                if !expanded {
                    let followup_display =
                        unsafe { get(context, call, 9, document.wrapping_add(1))? }.integer;
                    let followup = unsafe { get(context, call, 5, followup_display)? }.integer;
                    let first_level = unsafe { get(context, call, 6, followup)? }.integer as i32;
                    let second_level = level(
                        unsafe { get(context, call, 6, followup.wrapping_add(1))? }.integer as i32,
                    );
                    if whitespace(first_level) && level(current) > second_level {
                        need_white = true;
                    }
                    head_tail = unsafe { get(context, call, 15, followup)? }.integer & 1 != 0;
                }
            } else if whitespace(current) {
                if need_white {
                    need_white = whitespace(next);
                }
            } else if level(current) > 0x400 && level(next) < level(current) {
                need_white = whitespace(next);
            }
        }
        let marker = Rect {
            left: one.left,
            top: y,
            right: one.right,
            bottom: y + unsafe { get(context, call, 2, 0)? }.integer as f64,
        };
        let kind = unsafe { get(context, call, 4, 0)? }.integer;
        if kind == 1 {
            if first {
                let mut text = if document >= 0 {
                    document.wrapping_add(1).to_string()
                } else {
                    String::new()
                };
                let flags = unsafe { get(context, call, 16, 0)? }.integer;
                if flags & 0xc0 != 0 {
                    if flags & 0x40 != 0 {
                        let fold = unsafe { get(context, call, 6, document)? }.integer as i32;
                        text = format!(
                            "{}{} {:03X} {:03X}",
                            if header(fold) { 'H' } else { '_' },
                            if whitespace(fold) { 'W' } else { '_' },
                            level(fold),
                            fold as u32 >> 16
                        );
                    } else {
                        text = format!(
                            "{:X}",
                            unsafe { get(context, call, 17, document)? }.integer as u32
                        );
                    }
                }
                let length = text.len();
                text.push('\0');
                let width = unsafe {
                    invoke(
                        context,
                        call,
                        19,
                        0,
                        Value {
                            data: text.as_mut_ptr().cast(),
                            length,
                            ..Value::default()
                        },
                    )?
                }
                .real;
                let padding = unsafe { get(context, call, 18, 0)? }.integer as f64;
                let number = Rect {
                    left: marker.right - width - padding,
                    ..marker
                };
                let baseline = number.top + unsafe { get(context, call, 21, 0)? }.real;
                unsafe {
                    invoke(
                        context,
                        call,
                        20,
                        0,
                        Value {
                            real: baseline,
                            rect: number,
                            data: text.as_mut_ptr().cast(),
                            length,
                            ..Value::default()
                        },
                    )?;
                }
            } else if unsafe { get(context, call, 22, 0)? }.integer & 4 != 0 {
                let right = marker.right - unsafe { get(context, call, 23, 0)? }.integer as f64;
                let wrap = Rect {
                    right,
                    left: right - unsafe { get(context, call, 24, 0)? }.real,
                    ..marker
                };
                let custom = unsafe { get(context, call, 25, 0)? }.integer != 0;
                unsafe {
                    invoke(
                        context,
                        call,
                        if custom { 27 } else { 26 },
                        0,
                        Value {
                            rect: wrap,
                            ..Value::default()
                        },
                    )?;
                }
            }
        } else if (kind == 4 || kind == 5)
            && unsafe { get(context, call, 28, document)? }.integer != 0
                && unsafe { get(context, call, 29, 0)? }.integer != 0
            {
                if first {
                    let style = unsafe { get(context, call, 30, 0)? }
                        .integer
                        .wrapping_add(unsafe { get(context, call, 31, 0)? }.integer);
                    let color = unsafe { index(context, call, 32, style as usize)? }.integer;
                    unsafe {
                        fill(context, call, marker, color)?;
                    }
                    let mut text = marker;
                    if unsafe { get(context, call, 4, 0)? }.integer == 5 {
                        text.left =
                            text.right - unsafe { get(context, call, 34, 0)? }.integer as f64 - 3.;
                    }
                    unsafe {
                        invoke(
                            context,
                            call,
                            35,
                            0,
                            Value {
                                rect: text,
                                ..Value::default()
                            },
                        )?;
                    }
                } else {
                    let annotations = unsafe { get(context, call, 36, document)? }.integer;
                    if annotations != 0 && visible > last_visible.wrapping_sub(annotations) {
                        let style = unsafe { get(context, call, 30, 0)? }
                            .integer
                            .wrapping_add(unsafe { get(context, call, 31, 0)? }.integer);
                        let color = unsafe { index(context, call, 32, style as usize)? }.integer;
                        unsafe {
                            fill(context, call, marker, color)?;
                        }
                    }
                }
            }
        marks &= unsafe { get(context, call, 3, 0)? }.integer as i32;
        if marks != 0 {
            let mut bars = marks;
            for index_bit in 0..32 {
                if bars == 0 {
                    break;
                }
                if bars & 1 != 0 && unsafe { index(context, call, 14, index_bit)? }.integer == 33 {
                    let mask = bit(index_bit as i32);
                    let before = if first {
                        unsafe { get(context, call, 11, document.wrapping_sub(1))? }.integer as i32
                            & mask
                            != 0
                    } else {
                        true
                    };
                    let after = if last {
                        unsafe { get(context, call, 11, document.wrapping_add(1))? }.integer as i32
                            & mask
                            != 0
                    } else {
                        true
                    };
                    let part = match (before, after) {
                        (true, true) => 2,
                        (true, false) => 3,
                        (false, true) => 1,
                        (false, false) => 4,
                    };
                    unsafe {
                        invoke(
                            context,
                            call,
                            37,
                            index_bit,
                            Value {
                                integer: part,
                                rect: marker,
                                ..Value::default()
                            },
                        )?;
                    }
                }
                bars >>= 1;
            }
            for index_bit in 0..32 {
                if marks == 0 {
                    break;
                }
                if marks & 1 != 0 && unsafe { index(context, call, 14, index_bit)? }.integer != 33 {
                    let part = if unsafe { folding(context, call)? } {
                        notex_margin_highlight_part(
                            unsafe { get(context, call, 15, document)? }.integer as u32,
                            first,
                            head_tail,
                            expanded,
                        )
                    } else {
                        0
                    };
                    unsafe {
                        invoke(
                            context,
                            call,
                            37,
                            index_bit,
                            Value {
                                integer: part as isize,
                                rect: marker,
                                ..Value::default()
                            },
                        )?;
                    }
                }
                marks >>= 1;
            }
        }
        visible = visible.wrapping_add(1);
        y += unsafe { get(context, call, 2, 0)? }.integer as f64;
    }
    Ok(())
}

unsafe fn paint(
    context: *mut c_void,
    call: Call,
    top: isize,
    rc: Rect,
    margin: Rect,
) -> Result<(), ()> {
    let mut one = Rect {
        right: margin.left,
        ..margin
    };
    if one.bottom < rc.bottom {
        one.bottom = rc.bottom;
    }
    let origin = unsafe { get(context, call, 0, 0)? };
    let count = unsafe { get(context, call, 38, 0)? }.integer as usize;
    for item in 0..count {
        let descriptor = unsafe { index(context, call, 39, item)? };
        if descriptor.real <= 0. {
            continue;
        }
        one.left = one.right;
        one.right = one.left + descriptor.real;
        if descriptor.integer != 1 && unsafe { folding(context, call)? } {
            let invert = (origin.real as i32) & 1 != 0;
            unsafe {
                invoke(
                    context,
                    call,
                    43,
                    0,
                    Value {
                        integer: invert as isize,
                        rect: one,
                        ..Value::default()
                    },
                )?;
            }
        } else {
            let color = if descriptor.integer == 1 {
                unsafe { get(context, call, 42, 0)? }.integer
            } else {
                match descriptor.integer {
                    2 => unsafe { get(context, call, 40, 0)? }.integer,
                    3 => unsafe { get(context, call, 41, 0)? }.integer,
                    6 => descriptor.rect.right as u32 as isize,
                    _ => unsafe { get(context, call, 42, 0)? }.integer,
                }
            };
            unsafe {
                fill(context, call, one, color)?;
            }
        }
        if unsafe { folding(context, call)? } && unsafe { get(context, call, 44, 0)? }.integer != 0
        {
            let on_screen = unsafe { get(context, call, 45, 0)? }.integer;
            let last = unsafe { get(context, call, 5, top.wrapping_add(on_screen))? }
                .integer
                .wrapping_add(1);
            let caret = unsafe { get(context, call, 46, 0)? }.integer;
            let line = unsafe { get(context, call, 47, caret)? }.integer;
            unsafe {
                invoke(
                    context,
                    call,
                    48,
                    last as usize,
                    Value {
                        integer: line,
                        ..Value::default()
                    },
                )?;
            }
        }
        unsafe {
            invoke(
                context,
                call,
                49,
                item,
                Value {
                    rect: one,
                    ..Value::default()
                },
            )?;
        }
    }
    let blank = Rect {
        left: one.right,
        ..margin
    };
    let color = unsafe { get(context, call, 40, 0)? }.integer;
    unsafe {
        fill(context, call, blank, color)?;
    }
    Ok(())
}
unsafe fn pixmaps(context: *mut c_void, call: Call) -> Result<(), ()> {
    if unsafe { get(context, call, 50, 0)? }.integer != 0 {
        return Ok(());
    }
    unsafe {
        index(context, call, 51, 0)?;
        index(context, call, 51, 1)?;
    }
    let mut fill = unsafe { get(context, call, 54, 0)? }.integer;
    let mut stripes = unsafe { get(context, call, 55, 0)? }.integer;
    if stripes as u32 != u32::MAX {
        fill = stripes;
    }
    let background = unsafe { get(context, call, 56, 0)? }.integer;
    if background & (1 << 32) != 0 {
        fill = background as u32 as isize;
    }
    let highlight = unsafe { get(context, call, 57, 0)? }.integer;
    if highlight & (1 << 32) != 0 {
        stripes = highlight as u32 as isize;
    }
    let rectangle = Rect {
        left: 0.,
        top: 0.,
        right: 8.,
        bottom: 8.,
    };
    unsafe {
        invoke(
            context,
            call,
            52,
            0,
            Value {
                integer: fill,
                rect: rectangle,
                ..Value::default()
            },
        )?;
        invoke(
            context,
            call,
            52,
            1,
            Value {
                integer: stripes,
                rect: rectangle,
                ..Value::default()
            },
        )?;
    }
    for y in 0..8 {
        for x in (y % 2..8).step_by(2) {
            let pixel = Rect {
                left: x as f64,
                top: y as f64,
                right: (x + 1) as f64,
                bottom: (y + 1) as f64,
            };
            unsafe {
                invoke(
                    context,
                    call,
                    52,
                    0,
                    Value {
                        integer: stripes,
                        rect: pixel,
                        ..Value::default()
                    },
                )?;
                invoke(
                    context,
                    call,
                    52,
                    1,
                    Value {
                        integer: fill,
                        rect: pixel,
                        ..Value::default()
                    },
                )?;
            }
        }
    }
    unsafe {
        index(context, call, 53, 0)?;
        index(context, call, 53, 1)?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_margin_view_run(
    context: *mut c_void,
    operation: u32,
    top: isize,
    rc: *const Rect,
    margin: *const Rect,
    call: Call,
) -> bool {
    match operation {
        0 => unsafe { pixmaps(context, call) },
        1 => unsafe { paint_one(context, call, *rc, *margin) },
        2 => unsafe { paint(context, call, top, *rc, *margin) },
        _ => Err(()),
    }
    .is_ok()
}
