// Compact unsigned position packing for Scintilla undo history.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::mem::size_of;
use std::slice;

const BYTES: usize = size_of::<usize>();

#[repr(C)]
struct Width {
    size: usize,
    max_value: usize,
}

#[unsafe(no_mangle)]
extern "C" fn notex_scaled_vector_width(value: usize) -> Width {
    let size = ((usize::BITS - value.leading_zeros()) as usize)
        .div_ceil(8)
        .max(1);
    Width {
        size,
        max_value: usize::MAX >> ((BYTES - size) * 8),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scaled_vector_read(bytes: *const u8, width: usize) -> usize {
    let packed = unsafe { slice::from_raw_parts(bytes, width) };
    let mut value = [0; BYTES];
    value[BYTES - width..].copy_from_slice(packed);
    usize::from_be_bytes(value)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scaled_vector_write(bytes: *mut u8, width: usize, value: usize) {
    let packed = unsafe { slice::from_raw_parts_mut(bytes, width) };
    packed.copy_from_slice(&value.to_be_bytes()[BYTES - width..]);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scaled_vector_widen(
    bytes: *mut u8,
    count: usize,
    old: usize,
    new: usize,
) {
    if count == 0 {
        return;
    }
    let packed = unsafe { slice::from_raw_parts_mut(bytes, count * new) };
    // Work backward so expanding an entry keeps the earlier bytes readable.
    for index in (0..count).rev() {
        let source = index * old;
        let end = (index + 1) * new;
        packed.copy_within(source..source + old, end - old);
        packed[index * new..end - old].fill(0);
    }
}
