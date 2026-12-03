//! Lexilla's property storage and byte/string helpers behind its existing ABI.
use std::{
    collections::BTreeMap,
    ffi::{c_char, c_void},
};

struct Properties(BTreeMap<Vec<u8>, Vec<u8>>);

unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, length) }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_lexilla_properties_new() -> *mut c_void {
    Box::into_raw(Box::new(Properties(BTreeMap::new()))).cast()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_properties_drop(properties: *mut c_void) {
    if !properties.is_null() {
        drop(unsafe { Box::from_raw(properties.cast::<Properties>()) });
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_properties_set(
    properties: *mut c_void,
    key: *const u8,
    key_length: usize,
    value: *const u8,
    value_length: usize,
) -> bool {
    let Some(current) = (unsafe { properties.cast::<Properties>().as_ref() }) else {
        return false;
    };
    let key = unsafe { bytes(key, key_length) };
    let value = unsafe { bytes(value, value_length) };
    if current
        .0
        .get(key)
        .is_some_and(|previous| &previous[..previous.len() - 1] == value)
    {
        return false;
    }
    // A caller may pass a view returned by Get back to Set. Copy its bytes
    // before taking mutable access or replacing the old value.
    let key = key.to_vec();
    let mut terminated = Vec::with_capacity(value.len() + 1);
    terminated.extend_from_slice(value);
    terminated.push(0);
    unsafe { &mut *properties.cast::<Properties>() }
        .0
        .insert(key, terminated);
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_properties_get(
    properties: *const c_void,
    key: *const u8,
    key_length: usize,
) -> *const c_char {
    unsafe { properties.cast::<Properties>().as_ref() }
        .and_then(|properties| properties.0.get(unsafe { bytes(key, key_length) }))
        .map_or(c"".as_ptr(), |value| value.as_ptr().cast())
}

unsafe extern "C" {
    fn atoi(value: *const c_char) -> i32;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_properties_integer(
    properties: *const c_void,
    key: *const u8,
    key_length: usize,
    default_value: i32,
) -> i32 {
    let value = unsafe { notex_lexilla_properties_get(properties, key, key_length) };
    if unsafe { *value } == 0 {
        default_value
    } else {
        // Preserve the Windows CRT's whitespace, prefix and overflow semantics.
        unsafe { atoi(value) }
    }
}

unsafe fn compare(a: *const u8, b: *const u8, length: usize) -> i32 {
    for index in 0..length {
        let a = unsafe { *a.add(index) };
        let b = unsafe { *b.add(index) };
        if a == 0 || b == 0 {
            return i32::from(a as i8) - i32::from(b as i8);
        }
        if a != b {
            let upper_a = a.to_ascii_uppercase();
            let upper_b = b.to_ascii_uppercase();
            if upper_a != upper_b {
                return i32::from(upper_a as i8) - i32::from(upper_b as i8);
            }
        }
    }
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_compare(a: *const u8, b: *const u8) -> i32 {
    unsafe { compare(a, b, usize::MAX) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_compare_n(a: *const u8, b: *const u8, length: usize) -> i32 {
    unsafe { compare(a, b, length) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_equal(
    a: *const u8,
    a_length: usize,
    b: *const u8,
    b_length: usize,
) -> bool {
    a_length == b_length
        && unsafe { bytes(a, a_length) }.eq_ignore_ascii_case(unsafe { bytes(b, b_length) })
}

type Element = unsafe extern "C" fn(*const c_void, usize, *mut usize) -> *const u8;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexilla_in_list(
    value: *const u8,
    length: usize,
    elements: *const c_void,
    count: usize,
    element: Element,
    insensitive: bool,
) -> bool {
    let value = unsafe { bytes(value, length) };
    (0..count).any(|index| {
        let mut length = 0;
        let pointer = unsafe { element(elements, index, &mut length) };
        let candidate = unsafe { bytes(pointer, length) };
        if insensitive {
            value.eq_ignore_ascii_case(candidate)
        } else {
            value == candidate
        }
    })
}
