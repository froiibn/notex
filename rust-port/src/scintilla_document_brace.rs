//! Document brace matching/style-run traversal over native read-only accessors.
use std::ffi::c_void;
type Probe = unsafe extern "C" fn(*const c_void, u32, isize, i32) -> isize;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_brace_match(
    context: *const c_void,
    probe: Probe,
    mut position: isize,
    start: isize,
    use_start: bool,
    code_page: i32,
) -> isize {
    let brace = unsafe { probe(context, 0, position, 0) } as u8;
    let (opposite, direction) = match brace {
        b'(' => (b')', 1),
        b')' => (b'(', -1),
        b'[' => (b']', 1),
        b']' => (b'[', -1),
        b'{' => (b'}', 1),
        b'}' => (b'{', -1),
        b'<' => (b'>', 1),
        b'>' => (b'<', -1),
        _ => return -1,
    };
    let style = unsafe { probe(context, 1, position, 0) };
    let mut depth = 1_i32;
    position = if use_start {
        start
    } else {
        position.wrapping_add(direction)
    };
    let max_safe = if code_page != 0 && code_page != 65001 {
        (unsafe { probe(context, 4, 0, 0) } as u8).max(1) - 1
    } else {
        u8::MAX
    };
    while position >= 0 && position < unsafe { probe(context, 3, 0, 0) } {
        let value = unsafe { probe(context, 0, position, 0) } as u8;
        if (value == brace || value == opposite)
            && (position > unsafe { probe(context, 2, 0, 0) }
                || unsafe { probe(context, 1, position, 0) } == style)
            && (value <= max_safe
                || position == unsafe { probe(context, 5, position, direction as i32) })
        {
            depth = depth.wrapping_add(if value == brace { 1 } else { -1 });
            if depth == 0 {
                return position;
            }
        }
        position = position.wrapping_add(direction);
    }
    -1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_extend_style(
    context: *const c_void,
    probe: Probe,
    mut position: isize,
    delta: i32,
    single_line: bool,
) -> isize {
    let initial = unsafe { probe(context, 6, position, 0) } as u8;
    if delta < 0 {
        while position > 0
            && unsafe { probe(context, 6, position, 0) } as u8 == initial
            && (!single_line
                || !matches!(
                    unsafe { probe(context, 0, position, 0) } as u8,
                    b'\r' | b'\n'
                ))
        {
            position -= 1;
        }
        position.wrapping_add(1)
    } else {
        while position < unsafe { probe(context, 3, 0, 0) }
            && unsafe { probe(context, 6, position, 0) } as u8 == initial
            && (!single_line
                || !matches!(
                    unsafe { probe(context, 0, position, 0) } as u8,
                    b'\r' | b'\n'
                ))
        {
            position = position.wrapping_add(1);
        }
        position
    }
}
