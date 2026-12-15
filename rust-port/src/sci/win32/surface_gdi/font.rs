//! The font of SurfaceGDI.cxx.

use std::any::Any;
use std::ptr;

use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, DeleteDC, DeleteObject, GetGlyphIndicesW, GetObjectW, SelectObject, DEFAULT_CHARSET, GGI_MARK_NONEXISTING_GLYPHS, HFONT, LF_FACESIZE,
    LOGFONTW,
};

use crate::sci::document::CP_UTF8;
use crate::sci::geometry::lround;
use crate::sci::scintilla_types::CharacterSet;
use crate::sci::surface::{Font, FontParameters};
use crate::sci::win32::text::text_wide;
use crate::sci::win32::{font_win, FontWin};

/// `FontGDI_Allocate`: a font for `Technology::Default`. GDI has no use for the locale and
/// the stretch.
pub fn allocate(fp: &FontParameters<'_>) -> Box<dyn FontWin> {
    let lf = log_font(fp);
    let hfont = unsafe { CreateFontIndirectW(&lf) };
    Box::new(FontGdi { hfont, hangul: hangul_font(hfont, &lf), character_set: fp.character_set })
}

/// The face that draws Hangul for a font without it. Windows has had it since Vista.
const HANGUL_FACE: &str = "Malgun Gothic";
/// The glyph that tells whether a font has Hangul.
const HANGUL_PROBE: u16 = 0xAC00;

/// The font for Hangul when `hfont` has none, or null. GDI would draw Hangul in such a font
/// (Consolas, the default) with a font it picks and shrinks to the height of the line of
/// `hfont`: Malgun Gothic about a fifth smaller, which at 100 % comes out thin and short
/// beside the Latin letters. This font has the em size of `hfont`, the way DirectWrite
/// falls back.
fn hangul_font(hfont: HFONT, lf: &LOGFONTW) -> HFONT {
    if hfont.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        if hdc.is_null() {
            return ptr::null_mut();
        }
        let has_hangul = |font: HFONT| {
            SelectObject(hdc, font);
            let mut glyph = 0u16;
            GetGlyphIndicesW(hdc, &HANGUL_PROBE, 1, &mut glyph, GGI_MARK_NONEXISTING_GLYPHS) == 1 && glyph != 0xFFFF
        };
        let previous = SelectObject(hdc, hfont);
        let mut hangul = ptr::null_mut();
        if !has_hangul(hfont) {
            let mut fallback = LOGFONTW { lfCharSet: DEFAULT_CHARSET, lfFaceName: [0; LF_FACESIZE as usize], ..*lf };
            let name: Vec<u16> = HANGUL_FACE.encode_utf16().collect();
            fallback.lfFaceName[..name.len()].copy_from_slice(&name);
            let font = CreateFontIndirectW(&fallback);
            // A system without the face gets another one, which may have no Hangul either.
            if !font.is_null() && has_hangul(font) {
                hangul = font;
            } else if !font.is_null() {
                SelectObject(hdc, hfont);
                DeleteObject(font);
            }
        }
        SelectObject(hdc, previous);
        DeleteDC(hdc);
        hangul
    }
}

/// A copy of a font made by `CreateFontIndirectW`, or null.
fn copy_font(hfont: HFONT) -> HFONT {
    if hfont.is_null() {
        return ptr::null_mut();
    }
    let mut lf = LOGFONTW::default();
    unsafe {
        if GetObjectW(hfont, size_of::<LOGFONTW>() as i32, (&raw mut lf).cast()) == 0 {
            return ptr::null_mut();
        }
        CreateFontIndirectW(&lf)
    }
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

/// `FontGDI`. Takes ownership and deletes the fonts.
struct FontGdi {
    hfont: HFONT,
    /// For Hangul, when `hfont` has none. Null otherwise.
    hangul: HFONT,
    character_set: CharacterSet,
}

// SAFETY: fonts of GDI belong to the process, and this one does not change.
unsafe impl Send for FontGdi {}
unsafe impl Sync for FontGdi {}

impl Drop for FontGdi {
    fn drop(&mut self) {
        for font in [self.hfont, self.hangul] {
            if !font.is_null() {
                unsafe { DeleteObject(font) };
            }
        }
    }
}

impl Font for FontGdi {}

impl FontWin for FontGdi {
    fn h_font(&self) -> HFONT {
        copy_font(self.hfont)
    }

    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self { hfont: self.h_font(), hangul: copy_font(self.hangul), character_set: self.character_set })
    }

    fn get_character_set(&self) -> CharacterSet {
        self.character_set
    }
}

/// The handles inside a font of the drawing contract, if it is one of these.
#[derive(Clone, Copy)]
pub(super) struct FontHandles {
    /// Null when the system could not make the font.
    pub font: HFONT,
    /// For Hangul, when `font` has none. Null otherwise.
    pub hangul: HFONT,
}

pub(super) fn font_handles(font: Option<&dyn Font>) -> Option<FontHandles> {
    let font: &dyn Any = font_win(font)?;
    font.downcast_ref::<FontGdi>().map(|font| FontHandles { font: font.hfont, hangul: font.hangul })
}

/// The handle of the font itself.
pub(super) fn font_handle(font: Option<&dyn Font>) -> Option<HFONT> {
    font_handles(font).map(|handles| handles.font)
}
