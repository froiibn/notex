//! Style-byte mutation and gap splitting for CellBuffer's native inline buffers.
//! Original: scintilla/src/CellBuffer.cxx, copyright Neil Hodgson, Scintilla license.

#[repr(C)]
struct ChangedRange {
    start: isize,
    end: isize,
}
impl ChangedRange {
    fn empty() -> Self {
        Self { start: -1, end: -1 }
    }
}
#[repr(C)]
struct Lengths {
    first: isize,
    second: isize,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_copy_style_bytes(
    destination: *mut u8,
    source: *const u8,
    length: isize,
    offset: isize,
) -> ChangedRange {
    if length <= 0 {
        return ChangedRange::empty();
    }
    let length = length as usize;
    let mut start = 0;
    // Raw pointers allow a caller to pass its own style buffer as input.
    while start < length && unsafe { *destination.add(start) == *source.add(start) } {
        start += 1;
    }
    if start == length {
        return ChangedRange::empty();
    }
    let mut end = length - 1;
    while unsafe { *destination.add(end) == *source.add(end) } {
        end -= 1;
    }
    // Overlapping input was undefined for the original memcpy. A memmove-style
    // copy additionally preserves that input without taking aliased Rust refs.
    unsafe { std::ptr::copy(source.add(start), destination.add(start), end - start + 1) };
    ChangedRange {
        start: offset.wrapping_add(start as isize),
        end: offset.wrapping_add(end as isize),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_fill_style_bytes(
    destination: *mut u8,
    value: u8,
    length: isize,
    offset: isize,
) -> ChangedRange {
    if length <= 0 {
        return ChangedRange::empty();
    }
    let length = length as usize;
    let mut start = 0;
    while start < length && unsafe { *destination.add(start) == value } {
        start += 1;
    }
    if start == length {
        return ChangedRange::empty();
    }
    let mut end = length - 1;
    while unsafe { *destination.add(end) == value } {
        end -= 1;
    }
    unsafe { std::ptr::write_bytes(destination.add(start), value, end - start + 1) };
    ChangedRange {
        start: offset.wrapping_add(start as isize),
        end: offset.wrapping_add(end as isize),
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_cell_split_style_update(
    total: isize,
    gap: isize,
    position: isize,
    length: isize,
) -> Lengths {
    if position < 0 || position >= total || length <= 0 {
        return Lengths {
            first: 0,
            second: 0,
        };
    }
    let length = length.min(total - position);
    if position >= gap || length <= gap - position {
        Lengths {
            first: length,
            second: 0,
        }
    } else {
        Lengths {
            first: gap - position,
            second: length - (gap - position),
        }
    }
}
