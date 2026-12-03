// Packed annotation records for Scintilla's line, margin and EOL text.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;
use std::{mem::size_of, ptr, slice};

const INDIVIDUAL_STYLES: i16 = 0x100;

#[derive(Clone, Copy)]
#[repr(C)]
struct Header {
    style: i16,
    rows: i16,
    length: c_int,
}

#[repr(C)]
struct Layout {
    header: Header,
    size: usize,
}

impl Layout {
    fn new(length: usize, rows: usize, style: i16) -> Option<Self> {
        let text_size = c_int::try_from(length).ok()?;
        let rows = i16::try_from(rows).ok()?;
        let payload = length.checked_mul(if style == INDIVIDUAL_STYLES { 2 } else { 1 })?;
        let size = size_of::<Header>().checked_add(payload)?;
        if size > isize::MAX as usize {
            return None;
        }
        Some(Self {
            header: Header {
                style,
                rows,
                length: text_size,
            },
            size,
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_layout(
    length: usize,
    rows: usize,
    style: i16,
    out: *mut Layout,
) -> bool {
    let Some(layout) = Layout::new(length, rows, style) else {
        return false;
    };
    unsafe { out.write(layout) };
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_text_layout(
    text: *const u8,
    length: usize,
    style: i16,
    out: *mut Layout,
) -> bool {
    if length > c_int::MAX as usize {
        return false;
    }
    let text = unsafe { slice::from_raw_parts(text, length) };
    let rows = text.iter().filter(|&&byte| byte == b'\n').count() + 1;
    unsafe { notex_annotation_layout(length, rows, style, out) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_write_styles(
    record: *mut u8,
    length: usize,
    styles: *const u8,
) {
    if length == 0 {
        return;
    }
    let output = unsafe { record.add(size_of::<Header>() + length) };
    if styles.is_null() {
        unsafe { output.write_bytes(0, length) };
    } else {
        unsafe { ptr::copy(styles, output, length) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_write_record(
    record: *mut u8,
    layout: &Layout,
    text: *const u8,
    styles: *const u8,
) {
    let length = layout.header.length as usize;
    unsafe { record.cast::<Header>().write_unaligned(layout.header) };
    if length != 0 {
        unsafe { ptr::copy(text, record.add(size_of::<Header>()), length) };
    }
    if layout.header.style == INDIVIDUAL_STYLES {
        unsafe { notex_annotation_write_styles(record, length, styles) };
    }
}
