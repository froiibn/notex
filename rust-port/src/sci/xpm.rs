// Rust port of Scintilla's XPM.h and XPM.cxx: images in the X Pixmap (XPM) and RGBA
// formats.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original reads XPM data through C string pointers and trusts it. Here:
// - Text is read as a C string: it ends at its first NUL, and every byte read past the
//   end of a line or of the text reads as NUL. Lines of the text form run to the end of
//   the text, as the original's pointers into it do.
// - Missing lines read as empty. Pixel codes beyond a row continue into the next row as
//   in the original, and codes beyond the last row are dropped instead of overwriting
//   memory.
// - A negative pixel count, where the original throws `std::length_error` from
//   `std::vector::resize`, and an allocation failure are returned as `XpmError`.
// - An `RGBAImage` with a negative byte count holds no bytes (the original's behaviour
//   is undefined), and pixels set outside it are ignored.
// - `XPM::Init(const char *)` also accepts the lines form cast to `const char *`. That
//   reinterpretation is `Xpm::from_raw`; the safe entry points take the forms apart.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{c_char, CStr};

use super::geometry::{trunc_i32, ColourRGBA, PRectangle, BLACK};
use super::surface::Surface;

/// XPM data that the original rejects with an exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XpmError {
    /// The width times height is negative (`std::length_error`).
    Length,
    /// The pixels could not be allocated (`std::bad_alloc`).
    Allocation,
}

fn byte_at(text: &[u8], index: usize) -> u8 {
    text.get(index).copied().unwrap_or(0)
}

fn from(text: &[u8], start: usize) -> &[u8] {
    text.get(start..).unwrap_or(&[])
}

/// The text up to its first NUL.
fn c_string(text: &[u8]) -> &[u8] {
    text.iter().position(|&byte| byte == 0).map_or(text, |nul| &text[..nul])
}

fn next_field(s: &[u8]) -> &[u8] {
    let mut i = 0;
    // In case there are leading spaces in the string
    while byte_at(s, i) == b' ' {
        i += 1;
    }
    while byte_at(s, i) != 0 && byte_at(s, i) != b' ' {
        i += 1;
    }
    while byte_at(s, i) == b' ' {
        i += 1;
    }
    from(s, i)
}

/// Data lines in XPM can be terminated either with NUL or ".
fn measure_length(s: &[u8]) -> usize {
    let mut i = 0;
    while byte_at(s, i) != 0 && byte_at(s, i) != b'"' {
        i += 1;
    }
    i
}

/// `atoi`: leading white space, an optional sign and decimal digits; values beyond the
/// range of `int` saturate as the Windows runtime does.
pub(crate) fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while matches!(byte_at(s, i), b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r') {
        i += 1;
    }
    let negative = byte_at(s, i) == b'-';
    if matches!(byte_at(s, i), b'+' | b'-') {
        i += 1;
    }
    let mut value: i64 = 0;
    while byte_at(s, i).is_ascii_digit() {
        value = (value * 10 + i64::from(byte_at(s, i) - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn value_of_hex(ch: u8) -> u32 {
    match ch {
        b'0'..=b'9' => u32::from(ch - b'0'),
        b'A'..=b'F' => u32::from(ch - b'A') + 10,
        b'a'..=b'f' => u32::from(ch - b'a') + 10,
        _ => 0,
    }
}

fn colour_from_hex(val: &[u8]) -> ColourRGBA {
    let r = (value_of_hex(byte_at(val, 0)) * 16) + value_of_hex(byte_at(val, 1));
    let g = (value_of_hex(byte_at(val, 2)) * 16) + value_of_hex(byte_at(val, 3));
    let b = (value_of_hex(byte_at(val, 4)) * 16) + value_of_hex(byte_at(val, 5));
    ColourRGBA::rgb(r, g, b)
}

const COLOUR_TABLE_SIZE: usize = 256;

/// A pixmap in XPM format.
#[derive(Debug, Clone, PartialEq)]
pub struct Xpm {
    height: i32,
    width: i32,
    n_colours: i32,
    pixels: Vec<u8>,
    colour_code_table: [ColourRGBA; COLOUR_TABLE_SIZE],
    code_transparent: u8,
}

impl Default for Xpm {
    fn default() -> Self {
        Self { height: 1, width: 1, n_colours: 1, pixels: Vec::new(), colour_code_table: [ColourRGBA::default(); COLOUR_TABLE_SIZE], code_transparent: b' ' }
    }
}

impl Xpm {
    /// `XPM(const char *textForm)` for data in the text form ("/* XPM */" followed by
    /// quoted strings).
    pub fn from_text(text_form: &[u8]) -> Result<Self, XpmError> {
        let mut xpm = Self::default();
        xpm.init_text(text_form)?;
        Ok(xpm)
    }

    /// `XPM(const char *const *linesForm)`.
    pub fn from_lines(lines_form: &[&[u8]]) -> Result<Self, XpmError> {
        let mut xpm = Self::default();
        xpm.init_lines(Some(lines_form))?;
        Ok(xpm)
    }

    /// `XPM(const char *)` as the original takes it from applications: the text form, or
    /// otherwise the lines form cast to a character pointer.
    ///
    /// # Safety
    /// `text` must be null or point to a NUL terminated string; if that string does not
    /// start with "/* XPM */", `text` must instead point to an array of pointers to NUL
    /// terminated strings holding every line the first line announces.
    pub unsafe fn from_raw(text: *const c_char) -> Result<Self, XpmError> {
        let mut xpm = Self::default();
        if text.is_null() {
            xpm.init_lines(None)?;
            return Ok(xpm);
        }
        // The marker check reads at most nine bytes and stops at a NUL.
        let mut marker = [0u8; 9];
        for (i, slot) in marker.iter_mut().enumerate() {
            let byte = unsafe { *text.add(i) } as u8;
            *slot = byte;
            if byte == 0 {
                break;
            }
        }
        if &marker == b"/* XPM */" {
            let bytes = unsafe { CStr::from_ptr(text) }.to_bytes();
            xpm.init_text(bytes)?;
        } else {
            let lines = text.cast::<*const c_char>();
            let line = |i: usize| -> &[u8] {
                let p = unsafe { *lines.add(i) };
                if p.is_null() { &[] } else { unsafe { CStr::from_ptr(p) }.to_bytes() }
            };
            let line0 = line(0);
            let mut count = 1;
            let mut field = line0;
            let _width = atoi(field);
            field = next_field(field);
            let height = atoi(field);
            field = next_field(field);
            let n_colours = atoi(field);
            field = next_field(field);
            if atoi(field) == 1 {
                count += usize::try_from(n_colours).unwrap_or(0) + usize::try_from(height).unwrap_or(0);
            }
            let collected: Vec<&[u8]> = (0..count).map(line).collect();
            xpm.init_lines(Some(&collected))?;
        }
        Ok(xpm)
    }

    /// `Init(const char *textForm)` for the text form. Text that does not start with the
    /// XPM marker leaves the image as it was (the original would read it as the lines
    /// form; see `from_raw`).
    pub fn init_text(&mut self, text_form: &[u8]) -> Result<(), XpmError> {
        let text = c_string(text_form);
        // Test done is two parts to avoid possibility of overstepping the memory
        // if memcmp implemented strangely. Must be 4 bytes at least at destination.
        let starts = |marker: &[u8]| marker.iter().enumerate().all(|(i, &byte)| byte_at(text, i) == byte);
        if starts(b"/* X") && starts(b"/* XPM */") {
            // Build the lines form out of the text form
            let lines_form = Self::lines_form_from_text_form(text);
            if !lines_form.is_empty() {
                return self.init_lines(Some(&lines_form));
            }
        }
        Ok(())
    }

    /// `Init(const char *const *linesForm)`; `None` is the original's null pointer.
    pub fn init_lines(&mut self, lines_form: Option<&[&[u8]]>) -> Result<(), XpmError> {
        self.height = 1;
        self.width = 1;
        self.n_colours = 1;
        self.pixels.clear();
        self.code_transparent = b' ';
        let Some(lines) = lines_form else {
            return Ok(());
        };
        let line = |i: usize| -> &[u8] { lines.get(i).copied().unwrap_or(&[]) };

        self.colour_code_table = [BLACK; COLOUR_TABLE_SIZE];
        let mut line0 = line(0);
        self.width = atoi(line0);
        line0 = next_field(line0);
        self.height = atoi(line0);
        let count = self.width.wrapping_mul(self.height);
        if count < 0 {
            return Err(XpmError::Length);
        }
        let count = count as usize;
        self.pixels.try_reserve_exact(count).map_err(|_| XpmError::Allocation)?;
        self.pixels.resize(count, 0);
        line0 = next_field(line0);
        self.n_colours = atoi(line0);
        line0 = next_field(line0);
        if atoi(line0) != 1 {
            // Only one char per pixel is supported
            return Ok(());
        }

        for c in 0..usize::try_from(self.n_colours).unwrap_or(0) {
            let colour_def = line(c + 1);
            let code = byte_at(colour_def, 0);
            let colour_def = from(colour_def, 4);
            let mut colour = ColourRGBA::from_components(0, 0, 0, 0);
            if byte_at(colour_def, 0) == b'#' {
                colour = colour_from_hex(from(colour_def, 1));
            } else {
                self.code_transparent = code;
            }
            self.colour_code_table[usize::from(code)] = colour;
        }

        let n_colours = usize::try_from(self.n_colours).unwrap_or(0);
        let width = i64::from(self.width);
        for y in 0..i64::from(self.height).max(0) {
            let lform = line(y as usize + n_colours + 1);
            let len = measure_length(lform);
            for (x, &code) in lform[..len].iter().enumerate() {
                let index = y * width + x as i64;
                if let Some(pixel) = usize::try_from(index).ok().and_then(|index| self.pixels.get_mut(index)) {
                    *pixel = code;
                }
            }
        }
        Ok(())
    }

    fn colour_from_code(&self, ch: usize) -> ColourRGBA {
        self.colour_code_table[ch]
    }

    fn fill_run(&self, surface: &mut dyn Surface, code: i32, start_x: i32, y: i32, x: i32) {
        // The original compares the code with a plain `char`, so a transparent code
        // with the high bit set never matches.
        if (code != i32::from(self.code_transparent as i8)) && (start_x != x) {
            let rc = PRectangle::from_ints(start_x, y, x, y.wrapping_add(1));
            surface.fill_rectangle(rc, self.colour_from_code(code as usize).into());
        }
    }

    /// Decompose image into runs and use `fill_rectangle` for each run.
    pub fn draw(&self, surface: &mut dyn Surface, rc: PRectangle) {
        if self.pixels.is_empty() {
            return;
        }
        // Centre the pixmap
        let start_y = trunc_i32(rc.top + ((rc.height() - f64::from(self.height)) / 2.0));
        let start_x = trunc_i32(rc.left + ((rc.width() - f64::from(self.width)) / 2.0));
        for y in 0..self.height {
            let mut prev_code = 0;
            let mut x_start_run = 0;
            for x in 0..self.width {
                let code = i32::from(self.pixels[(y * self.width + x) as usize]);
                if code != prev_code {
                    self.fill_run(surface, prev_code, start_x.wrapping_add(x_start_run), start_y.wrapping_add(y), start_x.wrapping_add(x));
                    x_start_run = x;
                    prev_code = code;
                }
            }
            self.fill_run(surface, prev_code, start_x.wrapping_add(x_start_run), start_y.wrapping_add(y), start_x.wrapping_add(self.width));
        }
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn pixel_at(&self, x: i32, y: i32) -> ColourRGBA {
        if self.pixels.is_empty() || (x < 0) || (x >= self.width) || (y < 0) || (y >= self.height) {
            // Out of bounds -> transparent black
            return ColourRGBA::from_components(0, 0, 0, 0);
        }
        let code = self.pixels[(y * self.width + x) as usize];
        self.colour_from_code(usize::from(code))
    }

    /// The lines of the text form: each starts after an opening quote and runs to the
    /// end of the text. Empty when the strings do not match the announced height and
    /// number of colours.
    fn lines_form_from_text_form(text_form: &[u8]) -> Vec<&[u8]> {
        let mut lines_form = Vec::new();
        let mut count_quotes: i32 = 0;
        let mut strings: i32 = 1;
        let mut j = 0;
        while count_quotes < strings.wrapping_mul(2) && byte_at(text_form, j) != 0 {
            if byte_at(text_form, j) == b'"' {
                if count_quotes == 0 {
                    // First field: width, height, number of colours, chars per pixel
                    let mut line0 = from(text_form, j + 1);
                    // Skip width
                    line0 = next_field(line0);
                    // Add 1 line for each pixel of height
                    strings = strings.wrapping_add(atoi(line0));
                    line0 = next_field(line0);
                    // Add 1 line for each colour
                    strings = strings.wrapping_add(atoi(line0));
                }
                if count_quotes / 2 >= strings {
                    break; // Bad height or number of colours!
                }
                if (count_quotes & 1) == 0 {
                    lines_form.push(from(text_form, j + 1));
                }
                count_quotes += 1;
            }
            j += 1;
        }
        if byte_at(text_form, j) == 0 || count_quotes / 2 > strings {
            // Malformed XPM! Height + number of colours too high or too low
            lines_form.clear();
        }
        lines_form
    }
}

/// A translucent image stored as a sequence of RGBA bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct RgbaImage {
    height: i32,
    width: i32,
    scale: f32,
    pixel_bytes: Vec<u8>,
}

impl RgbaImage {
    pub const BYTES_PER_PIXEL: usize = 4;

    /// An image of `width` by `height` pixels, copied from `pixels` when given (missing
    /// bytes read as 0) and transparent black otherwise.
    pub fn new(width: i32, height: i32, scale: f32, pixels: Option<&[u8]>) -> Self {
        let mut image = Self { height, width, scale, pixel_bytes: Vec::new() };
        let count = usize::try_from(image.count_bytes()).unwrap_or(0);
        image.pixel_bytes.resize(count, 0);
        if let Some(pixels) = pixels {
            let available = pixels.len().min(count);
            image.pixel_bytes[..available].copy_from_slice(&pixels[..available]);
        }
        image
    }

    pub fn from_xpm(xpm: &Xpm) -> Self {
        let mut image = Self::new(xpm.get_width(), xpm.get_height(), 1.0, None);
        for y in 0..image.height {
            for x in 0..image.width {
                image.set_pixel(x, y, xpm.pixel_at(x, y));
            }
        }
        image
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_scale(&self) -> f32 {
        self.scale
    }

    pub fn get_scaled_height(&self) -> f32 {
        self.height as f32 / self.scale
    }

    pub fn get_scaled_width(&self) -> f32 {
        self.width as f32 / self.scale
    }

    pub fn count_bytes(&self) -> i32 {
        self.width.wrapping_mul(self.height).wrapping_mul(4)
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixel_bytes
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, colour: ColourRGBA) {
        let index = (i64::from(y) * i64::from(self.width) + i64::from(x)) * 4;
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        if let Some(pixel) = self.pixel_bytes.get_mut(index..index + 4) {
            // RGBA
            pixel[0] = colour.get_red();
            pixel[1] = colour.get_green();
            pixel[2] = colour.get_blue();
            pixel[3] = colour.get_alpha();
        }
    }

    /// Transform a block of pixels from RGBA to BGRA with premultiplied alpha.
    pub fn bgra_from_rgba(pixels_bgra: &mut [u8], pixels_rgba: &[u8], count: usize) {
        fn alpha_multiplied(value: u8, alpha: u8) -> u8 {
            ((u32::from(value) * u32::from(alpha) / 255) & 0xff) as u8
        }
        for (bgra, rgba) in pixels_bgra.as_chunks_mut::<{ Self::BYTES_PER_PIXEL }>().0.iter_mut().zip(pixels_rgba.as_chunks::<{ Self::BYTES_PER_PIXEL }>().0).take(count) {
            let alpha = rgba[3];
            // Input is RGBA, output is BGRA with premultiplied alpha
            bgra[2] = alpha_multiplied(rgba[0], alpha);
            bgra[1] = alpha_multiplied(rgba[1], alpha);
            bgra[0] = alpha_multiplied(rgba[2], alpha);
            bgra[3] = alpha;
        }
    }
}

/// A collection of `RgbaImage` pixmaps indexed by integer id.
#[derive(Debug)]
pub struct RgbaImageSet {
    images: BTreeMap<i32, Box<RgbaImage>>,
    /// Memorize largest height of the set.
    height: Cell<i32>,
    /// Memorize largest width of the set.
    width: Cell<i32>,
}

impl Default for RgbaImageSet {
    fn default() -> Self {
        Self::new()
    }
}

impl RgbaImageSet {
    pub fn new() -> Self {
        Self { images: BTreeMap::new(), height: Cell::new(-1), width: Cell::new(-1) }
    }

    /// Remove all images.
    pub fn clear(&mut self) {
        self.images.clear();
        self.height.set(-1);
        self.width.set(-1);
    }

    /// Add an image.
    pub fn add_image(&mut self, ident: i32, image: Box<RgbaImage>) {
        self.images.insert(ident, image);
        self.height.set(-1);
        self.width.set(-1);
    }

    /// Get image by id.
    pub fn get(&self, ident: i32) -> Option<&RgbaImage> {
        self.images.get(&ident).map(|image| &**image)
    }

    /// Give the largest height of the set.
    pub fn get_height(&self) -> i32 {
        if self.height.get() < 0 {
            for image in self.images.values() {
                self.height.set(self.height.get().max(image.get_height()));
            }
        }
        self.height.get().max(0)
    }

    /// Give the largest width of the set.
    pub fn get_width(&self) -> i32 {
        if self.width.get() < 0 {
            for image in self.images.values() {
                self.width.set(self.width.get().max(image.get_width()));
            }
        }
        self.width.get().max(0)
    }
}
