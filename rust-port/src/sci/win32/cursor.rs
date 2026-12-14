//! Cursors of PlatWin.cxx: the shared system cursors, and the arrow pointing right that
//! the margin uses, drawn to match the user's cursor size and colours.

use std::ptr;

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{COLORREF, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreatePen, CreateSolidBrush, DeleteObject, ExtCreatePen, GdiFlush, Polygon, SelectObject, BS_SOLID, HDC, LOGBRUSH, PS_ENDCAP_ROUND,
    PS_GEOMETRIC, PS_INSIDEFRAME, PS_JOIN_MITER,
};
use windows_sys::Win32::System::WindowsProgramming::MulDiv;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, LoadCursorW, HCURSOR, ICONINFO, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZENS, IDC_SIZEWE, IDC_UPARROW, IDC_WAIT,
    SM_CXCURSOR, SM_CYCURSOR,
};

use super::super::geometry::lround;
use super::super::platform_window::Cursor;
use super::bitmap::GdiBitMap;
use super::dpi::system_metrics_for_dpi;
use super::scintilla_win::system;
use super::screen::UserKey;
use super::USER_DEFAULT_SCREEN_DPI;

/// `ChooseCursor(Window::Cursor)`: the system cursor for a shape. There is no system
/// cursor for the reverse arrow (`load_reverse_arrow_cursor`), which becomes an arrow.
const fn system_cursor(curs: Cursor) -> PCWSTR {
    match curs {
        Cursor::Text => IDC_IBEAM,
        Cursor::Up => IDC_UPARROW,
        Cursor::Wait => IDC_WAIT,
        Cursor::Horizontal => IDC_SIZEWE,
        Cursor::Vertical => IDC_SIZENS,
        Cursor::Hand => IDC_HAND,
        Cursor::ReverseArrow | Cursor::Arrow | Cursor::Invalid => IDC_ARROW,
    }
}

/// Show a system cursor until the next one is set.
pub fn choose_cursor(curs: Cursor) {
    unsafe { system::set_cursor(LoadCursorW(ptr::null_mut(), system_cursor(curs))) };
}

/// `CursorHelper`: draws a cursor into a bitmap.
pub struct CursorHelper {
    bm: GdiBitMap,
    width: i32,
    height: i32,
    scale: f32,
}

impl CursorHelper {
    const BASE_SIZE: f32 = 32.0;
    /// The corners of the arrow in a square of `BASE_SIZE`, whose origin is the bottom
    /// left as in the bitmap.
    pub const ARROW: [[f32; 2]; 7] = [
        [32.0 - 12.73606, 32.0 - 19.04075],
        [32.0 - 7.80159, 32.0 - 19.04075],
        [32.0 - 9.82813, 32.0 - 14.91828],
        [32.0 - 6.88341, 32.0 - 13.42515],
        [32.0 - 4.62301, 32.0 - 18.05872],
        [32.0 - 1.26394, 32.0 - 14.78295],
        [32.0 - 1.26394, 32.0 - 30.57485],
    ];

    /// `None` when there is no bitmap to draw on.
    fn new(width: i32, height: i32) -> Option<Self> {
        // https://learn.microsoft.com/en-us/windows/win32/menurc/using-cursors#creating-a-cursor
        let mut bm = GdiBitMap::default();
        bm.create(ptr::null_mut(), width, height);
        bm.is_valid().then(|| Self { bm, width, height, scale: width as f32 / Self::BASE_SIZE })
    }

    pub fn dc(&self) -> HDC {
        self.bm.dc()
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// What to multiply the points of `ARROW` and the width of its outline with.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// `Create`: the cursor, null on failure.
    fn create(mut self) -> HCURSOR {
        unsafe {
            // Create an empty mask bitmap.
            let mono_bitmap = CreateBitmap(self.width, self.height, 1, 1, ptr::null());
            if mono_bitmap.is_null() {
                return ptr::null_mut();
            }
            // https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createiconindirect
            // hBitmap should not already be selected into a device context
            let info = ICONINFO { fIcon: 0, xHotspot: (self.width - 1) as u32, yHotspot: 0, hbmMask: mono_bitmap, hbmColor: self.bm.extract() };
            let cursor = CreateIconIndirect(&info);
            DeleteObject(mono_bitmap);
            cursor
        }
    }

    /// The part of `Draw` that uses GDI.
    fn draw_gdi(&self, fill_colour: COLORREF, stroke_colour: COLORREF) {
        let scaled = |value: f32| lround(f64::from(value * self.scale));
        let points = Self::ARROW.map(|[x, y]| POINT { x: scaled(x), y: scaled(y) });
        let pen_width = lround(f64::from(self.scale)) as u32;
        unsafe {
            let pen = if pen_width > 1 {
                let brush_parameters = LOGBRUSH { lbStyle: BS_SOLID, lbColor: stroke_colour, lbHatch: 0 };
                ExtCreatePen((PS_GEOMETRIC | PS_ENDCAP_ROUND | PS_JOIN_MITER) as u32, pen_width, &brush_parameters, 0, ptr::null())
            } else {
                CreatePen(PS_INSIDEFRAME, 1, stroke_colour)
            };
            let dc = self.bm.dc();
            let pen_old = SelectObject(dc, pen);
            let brush = CreateSolidBrush(fill_colour);
            let brush_old = SelectObject(dc, brush);
            Polygon(dc, points.as_ptr(), points.len() as i32);
            SelectObject(dc, pen_old);
            SelectObject(dc, brush_old);
            DeleteObject(pen);
            DeleteObject(brush);
            // GDI may still hold the drawing back; the original reads the pixels at once.
            GdiFlush();

            // Set the alpha values for each pixel in the cursor.
            let count = usize::try_from(self.width.wrapping_mul(self.height)).unwrap_or(0);
            for pixel in std::slice::from_raw_parts_mut(self.bm.pixels(), count) {
                if *pixel != 0 {
                    *pixel |= 0xFF00_0000;
                }
            }
        }
    }
}

/// Draws `CursorHelper::ARROW` with Direct2D (`CursorHelper::DrawD2D`): the helper, the
/// colour inside and the colour of the outline. Returns whether it succeeded.
pub type CursorPainter<'a> = dyn Fn(&CursorHelper, COLORREF, COLORREF) -> bool + 'a;

/// `LoadReverseArrowCursor`: a new cursor that the caller destroys, or null. Without a
/// Direct2D painter, or when it fails, the arrow is drawn with GDI, whose edges are not
/// smooth.
pub fn load_reverse_arrow_cursor(dpi: u32, direct2d: Option<&CursorPainter<'_>>) -> HCURSOR {
    // https://learn.microsoft.com/en-us/answers/questions/815036/windows-cursor-size
    const DEFAULT_CURSOR_BASE_SIZE: u32 = 32;
    const MAX_CURSOR_BASE_SIZE: u32 = 16 * (1 + 15); // 16*(1 + CursorSize)
    let mut cursor_base_size = 0;
    if let Some(key) = UserKey::open(w!("Control Panel\\Cursors"))
        && let Some(base_size) = key.dword(w!("CursorBaseSize"))
    {
        // CursorBaseSize is multiple of 16
        cursor_base_size = (base_size & !15).min(MAX_CURSOR_BASE_SIZE);
    }

    let (width, height) = if cursor_base_size > DEFAULT_CURSOR_BASE_SIZE {
        let size = unsafe { MulDiv(cursor_base_size as i32, dpi as i32, USER_DEFAULT_SCREEN_DPI as i32) };
        (size, size)
    } else {
        (system_metrics_for_dpi(SM_CXCURSOR, dpi), system_metrics_for_dpi(SM_CYCURSOR, dpi))
    };

    let Some(cursor_helper) = CursorHelper::new(width, height) else {
        return ptr::null_mut();
    };

    // 0x00BBGGRR: all but white inside an all but black outline, because pixels that are
    // exactly black are transparent.
    let mut fill_colour: COLORREF = 0x00FE_FFFF;
    let mut stroke_colour: COLORREF = 0x0001_0000;
    if let Some(key) = UserKey::open(w!("Software\\Microsoft\\Accessibility"))
        && let Some(cursor_type) = key.dword(w!("CursorType"))
    {
        const CUSTOM_COLOUR: u32 = 6;
        match cursor_type {
            // black
            1 | 4 => std::mem::swap(&mut fill_colour, &mut stroke_colour),
            CUSTOM_COLOUR => fill_colour = key.dword(w!("CursorColor")).unwrap_or(fill_colour),
            // 0, 3 white, 2, 5 invert
            _ => {}
        }
    }

    if !direct2d.is_some_and(|draw| draw(&cursor_helper, fill_colour, stroke_colour)) {
        cursor_helper.draw_gdi(fill_colour, stroke_colour);
    }
    cursor_helper.create()
}
