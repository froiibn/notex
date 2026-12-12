// The parameters of the messages of Scintilla's Editor.cxx and the structures of
// ScintillaStructures.h that they point to.
// Copyright 2019 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! Reading what an application passes by address. Null is accepted everywhere: where the
//! original dereferences it, it is empty text here. So are negative lengths, which the
//! original turns into exceptions or reads outside the buffer.

use std::ffi::{c_char, CStr};
use std::{ptr, slice};

use super::{Editor, EditorResult};
use crate::sci::document::{DocumentError, Status};
pub use crate::sci::edit_view::CharacterRangeFull;
use crate::sci::edit_view::Rectangle;
use crate::sci::geometry::Point;
use crate::sci::surface::SurfaceId;
use crate::sci::{Line, Position};

/// `CharacterRange`, with positions as the rich edit control has them.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterRange {
    pub cp_min: i32,
    pub cp_max: i32,
}

impl CharacterRange {
    pub fn full(self) -> CharacterRangeFull {
        CharacterRangeFull { cp_min: self.cp_min as Position, cp_max: self.cp_max as Position }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TextRange {
    pub chrg: CharacterRange,
    pub text: *mut c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TextRangeFull {
    pub chrg: CharacterRangeFull,
    pub text: *mut c_char,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TextToFind {
    pub chrg: CharacterRange,
    pub text: *const c_char,
    pub chrg_text: CharacterRange,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TextToFindFull {
    pub chrg: CharacterRangeFull,
    pub text: *const c_char,
    pub chrg_text: CharacterRangeFull,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RangeToFormat {
    pub hdc: SurfaceId,
    pub hdc_target: SurfaceId,
    pub rc: Rectangle,
    pub rc_page: Rectangle,
    pub chrg: CharacterRange,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RangeToFormatFull {
    pub hdc: SurfaceId,
    pub hdc_target: SurfaceId,
    pub rc: Rectangle,
    pub rc_page: Rectangle,
    pub chrg: CharacterRangeFull,
}

/// Text that ends at a NUL. Null is empty.
///
/// # Safety
/// `text` is null or points to such text, which stays as it is while the result is used.
pub(super) unsafe fn c_text<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() {
        return &[];
    }
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(text) }.to_bytes()
}

/// The two parameters of a message.
///
/// The methods that read or write memory are unsafe because only the message says which
/// parameter is an address, and of what.
#[derive(Debug, Clone, Copy)]
pub(super) struct Params {
    pub w: usize,
    pub l: isize,
}

impl Params {
    /// `PositionFromUPtr(wParam)`.
    pub fn position(self) -> Position {
        self.w as Position
    }

    /// `LineFromUPtr(wParam)`.
    pub fn line(self) -> Line {
        self.w as Line
    }

    pub fn w_int(self) -> i32 {
        self.w as i32
    }

    pub fn l_int(self) -> i32 {
        self.l as i32
    }

    pub fn w_true(self) -> bool {
        self.w != 0
    }

    pub fn l_true(self) -> bool {
        self.l != 0
    }

    /// The text at the second parameter, up to its NUL, or `None` for null.
    ///
    /// # Safety
    /// As for `c_text`.
    pub unsafe fn text<'a>(self) -> Option<&'a [u8]> {
        let text = self.l as *const c_char;
        // SAFETY: the caller's promise.
        (!text.is_null()).then(|| unsafe { c_text(text) })
    }

    /// The text at the first parameter, up to its NUL.
    ///
    /// # Safety
    /// As for `c_text`.
    pub unsafe fn w_text<'a>(self) -> &'a [u8] {
        // SAFETY: the caller's promise.
        unsafe { c_text(self.w as *const c_char) }
    }

    /// As many bytes as the first parameter says at the second parameter.
    ///
    /// # Safety
    /// The second parameter is null or points to that many bytes, which stay as they are
    /// while the result is used.
    pub unsafe fn sized_text<'a>(self) -> &'a [u8] {
        let length = usize::try_from(self.w as isize).unwrap_or(0);
        if self.l == 0 || length == 0 {
            return &[];
        }
        // SAFETY: the caller's promise.
        unsafe { slice::from_raw_parts(self.l as *const u8, length) }
    }

    /// `ViewFromParams`: sized text, or text up to its NUL for the size -1.
    ///
    /// # Safety
    /// As for `sized_text` or `c_text`.
    pub unsafe fn view<'a>(self) -> &'a [u8] {
        // SAFETY: the caller's promise.
        unsafe { if self.w as isize == -1 { self.text().unwrap_or_default() } else { self.sized_text() } }
    }

    /// `BytesResult`: writes bytes without a NUL to the second parameter, when that is not
    /// null. Returns their number.
    ///
    /// # Safety
    /// The second parameter is null or points to room for them.
    pub unsafe fn write_bytes(self, bytes: &[u8]) -> isize {
        if self.l != 0 {
            // SAFETY: the caller's promise.
            unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), self.l as *mut u8, bytes.len()) };
        }
        bytes.len() as isize
    }

    /// `StringResult`: writes text and a NUL to the second parameter, when that is not
    /// null. Returns the length without the NUL.
    ///
    /// # Safety
    /// The second parameter is null or points to room for both.
    pub unsafe fn write_string(self, text: &[u8]) -> isize {
        if self.l != 0 {
            let buffer = self.l as *mut u8;
            // SAFETY: the caller's promise.
            unsafe {
                ptr::copy_nonoverlapping(text.as_ptr(), buffer, text.len());
                buffer.add(text.len()).write(0);
            }
        }
        text.len() as isize
    }
}

/// Fails as the original's allocation does where this port's collections would end the
/// process. Only sizes an application chooses freely need it.
pub(super) fn check_allocation(count: usize, size_of_one: usize) -> EditorResult {
    const CERTAIN: usize = 0x10_0000;
    let bytes = count.saturating_mul(size_of_one);
    if bytes > CERTAIN && Vec::<u8>::new().try_reserve_exact(bytes).is_err() {
        return Err(DocumentError::Failure(Status::BAD_ALLOC));
    }
    Ok(())
}

impl Editor {
    /// `PointFromParameters`.
    pub(super) fn point_from_parameters(&self, p: Params) -> Point {
        Point::new(p.w as f64 - f64::from(self.vs().external_margin_width()), p.l as f64)
    }
}
