//! Memory bitmaps of PlatWin.cxx.

use std::ptr;

use windows_sys::Win32::Foundation::COLORREF;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPV5HEADER, BI_BITFIELDS, DIB_RGB_COLORS, HBITMAP, HDC,
};

/// `BitMapHeader`: 32 bits a pixel in BGRA order, compatible with
/// DXGI_FORMAT_B8G8R8A8_UNORM. A negative height is a bitmap whose first row is the top.
fn bit_map_header(width: i32, height: i32) -> BITMAPV5HEADER {
    BITMAPV5HEADER {
        bV5Size: size_of::<BITMAPV5HEADER>() as u32,
        bV5Width: width,
        bV5Height: height,
        bV5Planes: 1,
        bV5BitCount: 32,
        bV5Compression: BI_BITFIELDS,
        bV5RedMask: 0x00FF_0000,
        bV5GreenMask: 0x0000_FF00,
        bV5BlueMask: 0x0000_00FF,
        bV5AlphaMask: 0xFF00_0000,
        ..Default::default()
    }
}

/// `BitMapSection`: a bitmap and the address of its pixels, both null on failure.
pub fn bit_map_section(hdc: HDC, width: i32, height: i32) -> (HBITMAP, *mut COLORREF) {
    let bi = bit_map_header(width, height);
    let mut image = ptr::null_mut();
    let hbm = unsafe { CreateDIBSection(hdc, (&raw const bi).cast(), DIB_RGB_COLORS, &mut image, ptr::null_mut(), 0) };
    (hbm, image.cast())
}

/// `GDIBitMap`: the lifetime of a memory HBITMAP and its HDC, so there are no leaks.
#[derive(Debug)]
pub struct GdiBitMap {
    hdc: HDC,
    hbm: HBITMAP,
    hbm_original: HBITMAP,
    pixels: *mut COLORREF,
}

impl Default for GdiBitMap {
    fn default() -> Self {
        Self { hdc: ptr::null_mut(), hbm: ptr::null_mut(), hbm_original: ptr::null_mut(), pixels: ptr::null_mut() }
    }
}

impl GdiBitMap {
    /// `Create`: replace the bitmap. `is_valid` tells whether it worked.
    pub fn create(&mut self, hdc_base: HDC, width: i32, height: i32) {
        self.release();
        self.hdc = unsafe { CreateCompatibleDC(hdc_base) };
        if self.hdc.is_null() {
            return;
        }
        (self.hbm, self.pixels) = bit_map_section(self.hdc, width, height);
        if self.hbm.is_null() {
            return;
        }
        self.hbm_original = unsafe { SelectObject(self.hdc, self.hbm) };
    }

    pub fn release(&mut self) {
        unsafe {
            if !self.hbm_original.is_null() {
                // Deselect HBITMAP from HDC so it may be deleted.
                SelectObject(self.hdc, self.hbm_original);
            }
            self.hbm_original = ptr::null_mut();
            if !self.hbm.is_null() {
                DeleteObject(self.hbm);
            }
            self.hbm = ptr::null_mut();
            self.pixels = ptr::null_mut();
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
            }
            self.hdc = ptr::null_mut();
        }
    }

    /// `Extract`: deselect the bitmap from the device context but keep it, so it is still
    /// deleted here. The caller makes a copy and does not take ownership.
    pub fn extract(&mut self) -> HBITMAP {
        if !self.hbm_original.is_null() {
            unsafe { SelectObject(self.hdc, self.hbm_original) };
            self.hbm_original = ptr::null_mut();
        }
        self.hbm
    }

    /// `DC`.
    pub fn dc(&self) -> HDC {
        self.hdc
    }

    /// The first pixel, which `Create` gives its caller in the original. Null when there
    /// is no bitmap.
    pub fn pixels(&self) -> *mut COLORREF {
        self.pixels
    }

    /// `operator bool`.
    pub fn is_valid(&self) -> bool {
        !self.hdc.is_null() && !self.hbm.is_null()
    }
}

impl Drop for GdiBitMap {
    fn drop(&mut self) {
        self.release();
    }
}
