// Scintilla-compatible UTF conversion for the native Windows editor.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, mem::MaybeUninit, ptr, slice};

pub(crate) const INVALID: c_int = 8;
pub(crate) const WIDTH_MASK: c_int = 7;
const REPLACEMENT: u32 = 0xfffd;
const SUPPLEMENTAL: u32 = 0x10000;
const NO_SPACE: usize = usize::MAX;

pub(crate) const fn lead_width(byte: u8) -> usize {
    match byte {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    }
}

pub(crate) fn decode(bytes: &[u8]) -> u32 {
    let first = u32::from(bytes[0]);
    let trail = |byte| u32::from(byte & 0x3f);
    match bytes {
        [_, b] => ((first & 0x1f) << 6) | trail(*b),
        [_, b, c] => ((first & 0x0f) << 12) | (trail(*b) << 6) | trail(*c),
        [_, b, c, d] => ((first & 0x07) << 18) | (trail(*b) << 12) | (trail(*c) << 6) | trail(*d),
        _ => first,
    }
}

pub(crate) fn classify(text: &[u8]) -> c_int {
    let Some(&first) = text.first() else {
        return INVALID | 1;
    };
    if first < 0x80 {
        return 1;
    }
    let width = lead_width(first);
    let trail = |byte| matches!(byte, 0x80..=0xbf);
    let Some(bytes) = text.get(..width) else {
        return INVALID | 1;
    };
    match bytes {
        [_, b] if trail(*b) => 2,
        [a, b, c] if trail(*b) && trail(*c) => {
            if matches!((*a, *b), (0xe0, 0x80..=0x9f) | (0xed, 0xa0..=0xbf)) {
                INVALID | 1
            } else if matches!(
                (*a, *b, *c),
                (0xef, 0xbf, 0xbe | 0xbf) | (0xef, 0xb7, 0x90..=0xaf)
            ) {
                INVALID | 3
            } else {
                3
            }
        }
        [a, b, c, d] if trail(*b) && trail(*c) && trail(*d) => {
            // Scintilla applies this noncharacter check before checking the upper plane.
            if *b & 0xf == 0xf && *c == 0xbf && matches!(d, 0xbe | 0xbf) {
                INVALID | 4
            } else if matches!((*a, *b), (0xf0, 0x80..=0x8f) | (0xf4, 0x90..=0xbf)) {
                INVALID | 1
            } else {
                4
            }
        }
        _ => INVALID | 1,
    }
}

fn encode(value: c_int, bytes: &mut [u8; 4]) -> usize {
    let tail = |shift| 0x80 | ((value >> shift) as u8 & 0x3f);
    if value < 0x80 {
        bytes[0] = value as u8;
        1
    } else if value < 0x800 {
        bytes[..2].copy_from_slice(&[0xc0 | (value >> 6) as u8, tail(0)]);
        2
    } else if value < SUPPLEMENTAL as c_int {
        bytes[..3].copy_from_slice(&[0xe0 | (value >> 12) as u8, tail(6), tail(0)]);
        3
    } else {
        *bytes = [0xf0 | (value >> 18) as u8, tail(12), tail(6), tail(0)];
        4
    }
}

fn utf16_codepoints(text: &[u16]) -> impl Iterator<Item = u32> + '_ {
    let mut units = text.iter().copied();
    std::iter::from_fn(move || {
        let first = units.next()?;
        if first == 0 {
            return None;
        }
        if matches!(first, 0xd800..=0xdfff) {
            let second = units.next().unwrap_or(0);
            Some(SUPPLEMENTAL + (u32::from(first & 0x3ff) << 10) + u32::from(second & 0x3ff))
        } else {
            Some(u32::from(first))
        }
    })
}

fn surrogate_pair(value: u32) -> [u16; 2] {
    [
        (((value as i32).wrapping_sub(SUPPLEMENTAL as i32) >> 10) + 0xd800) as u16,
        (value as u16 & 0x3ff) + 0xdc00,
    ]
}

fn utf8_units(mut text: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    std::iter::from_fn(move || {
        let width = lead_width(*text.first()?);
        let (unit, rest) = text.split_at(width.min(text.len()));
        text = rest;
        Some((width, unit))
    })
}

fn fixed_chunks(mut text: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let classification = classify(text);
        if classification & INVALID != 0 {
            text = &text[1..];
            Some(b"\xef\xbf\xbd".as_slice())
        } else {
            let (unit, rest) = text.split_at((classification & WIDTH_MASK) as usize);
            text = rest;
            Some(unit)
        }
    })
}

// The adapters supply initialized pointers and lengths from C++ views/buffers.
// Empty C++ views may use null pointers, which are valid only as empty Rust slices.
unsafe fn input<'a, T>(bytes: *const T, count: usize) -> &'a [T] {
    if count == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(bytes, count) }
    }
}

unsafe fn output<'a, T>(bytes: *mut T, count: usize) -> &'a mut [MaybeUninit<T>] {
    if count == 0 {
        &mut []
    } else {
        unsafe { slice::from_raw_parts_mut(bytes.cast(), count) }
    }
}

fn write_units<T: Copy>(dest: &mut [MaybeUninit<T>], source: &[T]) {
    assert!(dest.len() >= source.len());
    // The source and destination slices do not overlap.
    unsafe { ptr::copy_nonoverlapping(source.as_ptr(), dest.as_mut_ptr().cast(), source.len()) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_classify_utf8(text: *const u8, length: usize) -> c_int {
    classify(unsafe { input(text, length) })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_unicode_from_utf8(text: *const u8, length: usize) -> u32 {
    let text = unsafe { input(text, length) };
    if let Some((width, unit)) = utf8_units(text).next()
        && width == unit.len()
    {
        return decode(unit);
    }
    REPLACEMENT
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_valid_utf8(text: *const u8, length: usize) -> bool {
    let mut text = unsafe { input(text, length) };
    while !text.is_empty() {
        let classification = classify(text);
        if classification & INVALID != 0 {
            return false;
        }
        text = &text[(classification & WIDTH_MASK) as usize..];
    }
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_fixed_utf8_length(text: *const u8, length: usize) -> usize {
    fixed_chunks(unsafe { input(text, length) })
        .map(<[u8]>::len)
        .sum()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_fix_utf8(
    text: *const u8,
    length: usize,
    dest: *mut u8,
    capacity: usize,
) {
    let mut dest = unsafe { output(dest, capacity) };
    for unit in fixed_chunks(unsafe { input(text, length) }) {
        let (write, rest) = dest.split_at_mut(unit.len());
        write_units(write, unit);
        dest = rest;
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn notex_scintilla_utf8_length(text: *const u16, length: usize) -> usize {
    utf16_codepoints(unsafe { input(text, length) })
        .map(|value| match value {
            0..=0x7f => 1,
            0x80..=0x7ff => 2,
            0x800..=0xffff => 3,
            _ => 4,
        })
        .sum()
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn notex_scintilla_utf8_position(
    text: *const u8,
    length: usize,
    target: usize,
) -> usize {
    let mut utf8_position = 0;
    let mut utf16_position = 0;
    for (width, _) in utf8_units(unsafe { input(text, length) }) {
        if utf16_position >= target {
            break;
        }
        utf8_position += width;
        utf16_position += 1 + usize::from(width == 4);
    }
    utf8_position
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn notex_scintilla_utf8_from_utf16(
    text: *const u16,
    length: usize,
    dest: *mut u8,
    capacity: usize,
) {
    let mut bytes = [0; 4];
    let mut written = 0;
    for value in utf16_codepoints(unsafe { input(text, length) }) {
        let width = encode(value as c_int, &mut bytes);
        // The caller provides space for all UTF-8 bytes. The original length
        // argument is used only to decide whether to append a NUL.
        unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), dest.add(written), width) };
        written += width;
    }
    if written < capacity {
        unsafe { dest.add(written).write(0) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_utf8_from_utf32(value: c_int, dest: *mut u8) {
    let mut bytes = [0; 4];
    let width = encode(value, &mut bytes);
    let (write, nul) = unsafe { output(dest, width + 1) }.split_at_mut(width);
    write_units(write, &bytes[..width]);
    nul[0].write(0);
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn notex_scintilla_utf16_length(text: *const u8, length: usize) -> usize {
    utf8_units(unsafe { input(text, length) })
        .map(|(width, unit)| 1 + usize::from(width == 4 && unit.len() == width))
        .sum()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_utf32_length(text: *const u8, length: usize) -> usize {
    utf8_units(unsafe { input(text, length) }).count()
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn notex_scintilla_utf16_from_utf8(
    text: *const u8,
    length: usize,
    dest: *mut u16,
    capacity: usize,
) -> usize {
    let dest = unsafe { output(dest, capacity) };
    let mut written = 0;
    for (width, unit) in utf8_units(unsafe { input(text, length) }) {
        if width != unit.len() {
            if let Some(out) = dest.get_mut(written) {
                out.write(u16::from(unit[0]));
                written += 1;
            }
            break;
        }
        let value = decode(unit);
        if width == 4 {
            let Some(pair) = dest.get_mut(written..written + 2) else {
                return NO_SPACE;
            };
            write_units(pair, &surrogate_pair(value));
            written += 2;
        } else {
            let Some(out) = dest.get_mut(written) else {
                return NO_SPACE;
            };
            out.write(value as u16);
            written += 1;
        }
    }
    written
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_utf32_from_utf8(
    text: *const u8,
    length: usize,
    dest: *mut u32,
    capacity: usize,
) -> usize {
    let dest = unsafe { output(dest, capacity) };
    let mut written = 0;
    for (width, unit) in utf8_units(unsafe { input(text, length) }) {
        let Some(out) = dest.get_mut(written) else {
            return if width == unit.len() {
                NO_SPACE
            } else {
                written
            };
        };
        out.write(if width == unit.len() {
            decode(unit)
        } else {
            u32::from(unit[0])
        });
        written += 1;
    }
    written
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_utf16_from_utf32(value: u32, dest: *mut u16) -> u32 {
    if value < SUPPLEMENTAL {
        unsafe { *dest = value as u16 };
        1
    } else {
        write_units(unsafe { output(dest, 2) }, &surrogate_pair(value));
        2
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn final_surrogate_uses_a_zero_partner_without_reading_past_the_view() {
        assert_eq!(super::utf16_codepoints(&[0xd801]).next(), Some(0x10400));
    }
}
