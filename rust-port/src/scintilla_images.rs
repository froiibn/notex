// XPM parsing and RGBA pixel operations for Scintilla's native image types.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};
use std::{ptr, slice};

const COLOURS: usize = 256;

#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    width: c_int,
    height: c_int,
    colours: c_int,
    bytes_per_pixel: c_int,
}

fn next_field(text: &[u8]) -> &[u8] {
    let start = text
        .iter()
        .position(|&byte| byte != b' ')
        .unwrap_or(text.len());
    let after = text[start..]
        .iter()
        .position(|&byte| byte == b' ')
        .unwrap_or(text.len() - start);
    let rest = &text[start + after..];
    let field = rest
        .iter()
        .position(|&byte| byte != b' ')
        .unwrap_or(rest.len());
    &rest[field..]
}

fn integer(text: &[u8]) -> c_int {
    let start = text
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(text.len());
    let text = &text[start..];
    let (negative, text) = match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    };
    let mut value: c_int = 0;
    for &byte in text.iter().take_while(|byte| byte.is_ascii_digit()) {
        value = value
            .saturating_mul(10)
            .saturating_add(c_int::from(byte - b'0'));
    }
    if negative { -value } else { value }
}

fn header(text: &[u8]) -> Header {
    let height = next_field(text);
    let colours = next_field(height);
    let bytes_per_pixel = next_field(colours);
    Header {
        width: integer(text),
        height: integer(height),
        colours: integer(colours),
        bytes_per_pixel: integer(bytes_per_pixel),
    }
}

unsafe fn line<'a>(text: *const u8) -> &'a [u8] {
    let mut count = 0;
    while !matches!(unsafe { *text.add(count) }, 0 | b'"') {
        count += 1;
    }
    unsafe { slice::from_raw_parts(text, count) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_xpm_header(text: *const u8, output: *mut Header) -> bool {
    let parsed = header(unsafe { line(text) });
    if parsed.width < 0
        || parsed.height < 0
        || parsed.colours < 0
        || parsed.width.checked_mul(parsed.height).is_none()
    {
        return false;
    }
    unsafe { output.write(parsed) };
    true
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_xpm_text_lines(
    text: *const u8,
    length: usize,
    sink: *mut c_void,
    append: unsafe extern "C-unwind" fn(*mut c_void, *const u8),
) -> bool {
    let bytes = unsafe { slice::from_raw_parts(text, length) };
    let mut quotes = bytes
        .iter()
        .enumerate()
        .filter_map(|(index, &byte)| (byte == b'"').then_some(index));
    let (Some(first), Some(last)) = (quotes.next(), quotes.next()) else {
        return false;
    };
    let metadata = header(&bytes[first + 1..last]);
    let Ok(rows) = usize::try_from(i64::from(metadata.height) + i64::from(metadata.colours)) else {
        return false;
    };
    unsafe { append(sink, text.add(first + 1)) };
    let mut last = last;
    for _ in 0..rows {
        let (Some(start), Some(end)) = (quotes.next(), quotes.next()) else {
            return false;
        };
        unsafe { append(sink, text.add(start + 1)) };
        last = end;
    }
    last + 1 < length
}

fn hex(byte: u8) -> u32 {
    match byte {
        b'0'..=b'9' => u32::from(byte - b'0'),
        b'A'..=b'F' => u32::from(byte - b'A') + 10,
        b'a'..=b'f' => u32::from(byte - b'a') + 10,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_xpm_decode(
    lines: *const *const u8,
    header: Header,
    pixels: *mut u8,
    palette: *mut [u32; COLOURS],
) -> u8 {
    let mut transparent = b' ';
    if header.bytes_per_pixel != 1 {
        return transparent;
    }
    let count = header.colours as usize;
    let palette = unsafe { &mut *palette };
    for index in 0..count {
        let definition = unsafe { line(*lines.add(index + 1)) };
        let Some(&key) = definition.first() else {
            continue;
        };
        palette[usize::from(key)] = match definition.get(4..) {
            Some([b'#', r1, r2, g1, g2, b1, b2, ..]) => {
                let red = hex(*r1) * 16 + hex(*r2);
                let green = hex(*g1) * 16 + hex(*g2);
                let blue = hex(*b1) * 16 + hex(*b2);
                red | (green << 8) | (blue << 16) | 0xff000000
            }
            _ => {
                transparent = key;
                0
            }
        };
    }
    let width = header.width as usize;
    if width > 0 {
        for y in 0..header.height as usize {
            let row = unsafe { line(*lines.add(count + y + 1)) };
            let len = row.len().min(width);
            unsafe { ptr::copy_nonoverlapping(row.as_ptr(), pixels.add(y * width), len) };
        }
    }
    transparent
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_xpm_draw(
    pixels: *const u8,
    width: c_int,
    height: c_int,
    origin_x: c_int,
    origin_y: c_int,
    transparent: c_int,
    sink: *mut c_void,
    draw: unsafe extern "C-unwind" fn(*mut c_void, c_int, c_int, c_int, c_int),
) {
    let width = width as usize;
    let pixels = unsafe { slice::from_raw_parts(pixels, width * height as usize) };
    for (y, row) in pixels.chunks_exact(width).enumerate() {
        let mut start = 0;
        let mut code = row[0];
        for (x, &next) in row.iter().enumerate().skip(1) {
            if next != code {
                if c_int::from(code) != transparent {
                    unsafe {
                        draw(
                            sink,
                            c_int::from(code),
                            origin_x + start as c_int,
                            origin_y + y as c_int,
                            origin_x + x as c_int,
                        )
                    };
                }
                code = next;
                start = x;
            }
        }
        if c_int::from(code) != transparent {
            unsafe {
                draw(
                    sink,
                    c_int::from(code),
                    origin_x + start as c_int,
                    origin_y + y as c_int,
                    origin_x + width as c_int,
                )
            };
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_rgba_set_pixel(dest: *mut u8, rgba: u32) {
    unsafe { ptr::copy_nonoverlapping(rgba.to_le_bytes().as_ptr(), dest, 4) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_rgba_to_bgra(dest: *mut u8, source: *const u8, count: usize) {
    for pixel in 0..count {
        let position = pixel * 4;
        let source = unsafe { source.add(position) };
        let dest = unsafe { dest.add(position) };
        let alpha = unsafe { *source.add(3) };
        let premultiply = |component| ((u16::from(component) * u16::from(alpha)) / 255) as u8;
        // Read/write order matches the original even when the buffers coincide.
        unsafe {
            *dest.add(2) = premultiply(*source);
            *dest.add(1) = premultiply(*source.add(1));
            *dest = premultiply(*source.add(2));
            *dest.add(3) = alpha;
        }
    }
}
