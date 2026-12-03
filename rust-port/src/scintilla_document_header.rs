//! Document header directional range containment and overlap predicates.
fn contains(start: isize, end: isize, position: isize, character: bool) -> bool {
    if start < end {
        position >= start
            && if character {
                position < end
            } else {
                position <= end
            }
    } else {
        (if character {
            position < start
        } else {
            position <= start
        }) && position >= end
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_range_query(
    start: isize,
    end: isize,
    a: isize,
    b: isize,
    operation: i32,
) -> bool {
    match operation {
        0 => contains(start, end, a, false),
        1 => contains(start, end, a, true),
        2 => contains(start, end, a, false) && contains(start, end, b, false),
        3 => {
            contains(start, end, a, false)
                || contains(start, end, b, false)
                || contains(a, b, start, false)
                || contains(a, b, end, false)
        }
        4 => a >= start && a < end,
        _ => false,
    }
}
