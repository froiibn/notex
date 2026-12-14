//! The font of SurfaceGDI.cxx.

use std::any::Any;
use std::ptr;

use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, GetObjectW, HFONT, LF_FACESIZE, LOGFONTW};

use crate::sci::document::CP_UTF8;
use crate::sci::geometry::lround;
use crate::sci::scintilla_types::CharacterSet;
use crate::sci::surface::{Font, FontParameters};
use crate::sci::win32::text::text_wide;
use crate::sci::win32::{font_win, FontWin};

/// `FontGDI_Allocate`: a font for `Technology::Default`. GDI has no use for the locale and
/// the stretch.
pub fn allocate(fp: &FontParameters<'_>) -> Box<dyn FontWin> {
    Box::new(FontGdi { hfont: unsafe { CreateFontIndirectW(&log_font(fp)) }, character_set: fp.character_set })
}

/// `Win32MapFontQuality`: NONANTIALIASED, ANTIALIASED, CLEARTYPE or DEFAULT_QUALITY.
fn font_quality(extra_font_flag: u32) -> u8 {
    match extra_font_flag & 0xF {
        1 => 3,
        2 => 4,
        3 => 5,
        _ => 0,
    }
}

/// `SetLogFont`.
pub(super) fn log_font(fp: &FontParameters<'_>) -> LOGFONTW {
    let mut lf = LOGFONTW {
        // The negative is to allow for leading
        lfHeight: lround(fp.size).wrapping_abs().wrapping_neg(),
        lfWeight: fp.weight.0,
        lfItalic: u8::from(fp.italic),
        lfCharSet: fp.character_set.0 as u8,
        lfQuality: font_quality(fp.extra_font_flag.0 as u32),
        ..LOGFONTW::default()
    };
    let name = text_wide(fp.face_name, CP_UTF8);
    // Leave room for the terminating NUL.
    let length = name.len().min(LF_FACESIZE as usize - 1);
    lf.lfFaceName[..length].copy_from_slice(&name[..length]);
    lf
}

/// `FontGDI`. Takes ownership and deletes the font.
struct FontGdi {
    hfont: HFONT,
    character_set: CharacterSet,
}

// SAFETY: fonts of GDI belong to the process, and this one does not change.
unsafe impl Send for FontGdi {}
unsafe impl Sync for FontGdi {}

impl Drop for FontGdi {
    fn drop(&mut self) {
        if !self.hfont.is_null() {
            unsafe { DeleteObject(self.hfont) };
        }
    }
}

impl Font for FontGdi {}

impl FontWin for FontGdi {
    fn h_font(&self) -> HFONT {
        let mut lf = LOGFONTW::default();
        unsafe {
            if GetObjectW(self.hfont, size_of::<LOGFONTW>() as i32, (&raw mut lf).cast()) == 0 {
                return ptr::null_mut();
            }
            CreateFontIndirectW(&lf)
        }
    }

    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self { hfont: self.h_font(), character_set: self.character_set })
    }

    fn get_character_set(&self) -> CharacterSet {
        self.character_set
    }
}

/// The handle inside a font of the drawing contract, if it is one of these. It is null when
/// the system could not make the font.
pub(super) fn font_handle(font: Option<&dyn Font>) -> Option<HFONT> {
    let font: &dyn Any = font_win(font)?;
    font.downcast_ref::<FontGdi>().map(|font| font.hfont)
}
