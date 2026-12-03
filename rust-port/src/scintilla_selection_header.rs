//! Runtime semantics of Selection.h; C++ retains constant-evaluation API only.
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd)]
#[repr(C)]
struct Position {
    byte: isize,
    virtual_space: isize,
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
#[repr(C)]
struct Pair {
    first: Position,
    second: Position,
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_make(byte: isize, virtual_space: isize) -> Position {
    Position {
        byte,
        virtual_space: virtual_space.max(0),
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_update(
    mut value: Position,
    kind: i32,
    argument: isize,
) -> Position {
    match kind {
        0 => value = Position::default(),
        1 => {
            value.byte = argument;
            value.virtual_space = 0;
        }
        2 => {
            if argument >= 0 {
                value.virtual_space = argument;
            }
        }
        3 => value.byte = value.byte.wrapping_add(argument),
        _ => {}
    }
    value
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_arithmetic(a: isize, b: isize, subtract: bool) -> isize {
    if subtract {
        a.wrapping_sub(b)
    } else {
        a.wrapping_add(b)
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_compare(a: Position, b: Position, kind: i32) -> bool {
    match kind {
        0 => a == b,
        1 => a != b,
        2 => a < b,
        _ => a.byte >= 0,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_pair_compare(a: Pair, b: Pair, order: bool) -> bool {
    if order { a < b } else { a == b }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_order(pair: Pair) -> Pair {
    if pair.first < pair.second {
        pair
    } else {
        Pair {
            first: pair.second,
            second: pair.first,
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_extend(pair: Pair, point: Position) -> Pair {
    Pair {
        first: pair.first.min(point),
        second: pair.second.max(point),
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_selection_header_boundary(pair: Pair, start: bool) -> Position {
    if pair.second < pair.first {
        if start { pair.second } else { pair.first }
    } else if start {
        pair.first
    } else {
        pair.second
    }
}
