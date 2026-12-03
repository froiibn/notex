//! SparseState orchestration. Native continuations own generic C++ values and
//! run between calls so no value construction, comparison or unwind crosses Rust.
#[repr(C)]
pub struct Frame {
    index: usize,
    low: usize,
    cursor: usize,
    limit: usize,
    position: isize,
    other_position: isize,
    flag: bool,
    changed: bool,
    stage: u32,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_sparse_control(
    frame: *mut Frame,
    kind: u32,
    size: usize,
    other_size: usize,
    input: isize,
    first: isize,
) -> u32 {
    let f = unsafe { &mut *frame };
    macro_rules! action {
        ($stage:expr, $action:expr) => {{
            f.stage = $stage;
            return $action;
        }};
    }
    loop {
        match (kind, f.stage) {
            // Set: delete first, then compare only when a preceding value exists.
            (0, 0) => {
                f.position = input;
                action!(1, 9);
            }
            (0, 1) if size != 0 => action!(2, 3),
            (0, 1) => action!(3, 4),
            (0, 2) if f.flag => action!(3, 4),
            (0, _) => return 0,
            // ValueAt: empty/front checks precede Find and its default T temporary.
            (1, 0) if size == 0 => action!(100, 7),
            (1, 0) => action!(1, 5),
            (1, 1) if input < f.position => action!(100, 7),
            (1, 1) => {
                f.position = input;
                action!(2, 1);
            }
            (1, 2) if f.index == size => {
                f.index = size - 1;
                action!(101, 8);
            }
            (1, 2) => action!(3, 6),
            (1, 3) => {
                if f.position > input {
                    f.index -= 1;
                }
                action!(101, 8);
            }
            // Delete returns true only after a native erase has completed.
            (2, 0) => {
                f.position = input;
                action!(1, 1);
            }
            (2, 1) if f.index != size => action!(2, 2),
            (2, stage) => {
                f.flag = stage == 2;
                return 0;
            }
            // StartAt keeps truncation before lookup, including T lifetimes.
            (4, 0) => {
                f.position = input;
                action!(1, 9);
            }
            (4, _) => return 15,
            // Merge ignores changes after the bound before comparing either tail.
            (3, 0) => {
                f.stage = 1;
                if let Some(after) = input.checked_add(1) {
                    f.position = after;
                    return 9;
                }
            }
            (3, 1) => {
                f.position = first;
                action!(2, 1);
            }
            (3, 2) => {
                f.low = f.index;
                f.cursor = 0;
                f.limit = other_size;
                f.stage = if size - f.low == other_size { 3 } else { 6 };
            }
            (3, 3) if f.cursor == f.limit => {
                f.flag = false;
                return 0;
            }
            (3, 3) => {
                f.index = f.low + f.cursor;
                action!(4, 11);
            }
            (3, 4) if f.position != f.other_position => f.stage = 6,
            (3, 4) => action!(5, 12),
            (3, 5) => {
                if f.flag {
                    f.cursor += 1;
                    f.stage = 3;
                } else {
                    f.stage = 6;
                }
            }
            (3, 6) => {
                f.stage = 7;
                if f.low != size {
                    f.index = f.low;
                    f.changed = true;
                    return 2;
                }
            }
            (3, 7) if size != 0 && other_size != 0 => action!(8, 13),
            (3, 7) => {
                f.index = 0;
                f.stage = 9;
            }
            (3, 8) => {
                f.index = usize::from(f.flag);
                f.stage = 9;
            }
            (3, 9) if f.index != other_size => {
                f.changed = true;
                action!(10, 14);
            }
            (3, _) => {
                f.flag = f.changed;
                return 0;
            }
            _ => return 0,
        }
    }
}
