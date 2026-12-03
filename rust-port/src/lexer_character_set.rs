//! CharacterSetArray bit operations over the existing native inline storage.
use std::ffi::c_char;

// Raw pointers deliberately avoid exclusive Rust slices: AddString's input may
// be a char view of the same native bit array that Add will modify.
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_set_add(
    bits: *mut u8,
    capacity: usize,
    limit: i32,
    value: i32,
) -> bool {
    if value < 0 || value >= limit || bits.is_null() {
        return false;
    }
    let index = value as usize >> 3;
    if index >= capacity {
        return false;
    }
    unsafe { *bits.add(index) |= 1 << (value & 7) };
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_set_add_string(
    bits: *mut u8,
    capacity: usize,
    limit: i32,
    text: *const c_char,
) -> bool {
    if text.is_null() {
        return false;
    }
    let mut input = text.cast::<u8>();
    let mut valid = true;
    loop {
        let value = unsafe { *input };
        if value == 0 {
            return valid;
        }
        valid &= unsafe { notex_character_set_add(bits, capacity, limit, i32::from(value)) };
        input = unsafe { input.add(1) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_set_init(
    bits: *mut u8,
    capacity: usize,
    limit: i32,
    base: i32,
    initial: *const c_char,
) -> bool {
    if bits.is_null() {
        return false;
    }
    unsafe { std::ptr::write_bytes(bits, 0, capacity) };
    let mut valid = unsafe { notex_character_set_add_string(bits, capacity, limit, initial) };
    for (flag, first, last) in [(1, b'a', b'z'), (2, b'A', b'Z'), (4, b'0', b'9')] {
        if base & flag != 0 {
            for value in first..=last {
                valid &=
                    unsafe { notex_character_set_add(bits, capacity, limit, i32::from(value)) };
            }
        }
    }
    valid
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_character_set_contains(
    bits: *const u8,
    capacity: usize,
    limit: i32,
    value: i32,
    after: bool,
) -> bool {
    if value < 0 {
        return false;
    }
    if value >= limit {
        return after;
    }
    let index = value as usize >> 3;
    !bits.is_null() && index < capacity && unsafe { *bits.add(index) & (1 << (value & 7)) != 0 }
}
