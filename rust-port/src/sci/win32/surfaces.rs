//! `Surface::Allocate` and `Font::Allocate` of SurfaceD2D.cxx: GDI for
//! `Technology::Default`, Direct2D and DirectWrite for the others.

use windows_sys::Win32::Foundation::COLORREF;

use super::cursor::CursorHelper;
use super::surface_d2d::targets;
use super::{surface_d2d, surface_gdi, DcTarget, FontWin, SurfaceFactory};
use crate::sci::scintilla_types::Technology;
use crate::sci::surface::{FontParameters, Surface};

/// `Font::Allocate`, for a `platform::FontFactory`.
pub fn allocate_font(fp: &FontParameters<'_>) -> Box<dyn FontWin> {
    if fp.technology == Technology::Default { surface_gdi::font::allocate(fp) } else { surface_d2d::font::allocate(fp) }
}

/// The surfaces of both, for the window of the editor and its list box.
pub struct Win32Surfaces;

impl SurfaceFactory for Win32Surfaces {
    fn allocate(&self, technology: Technology) -> Box<dyn Surface> {
        if technology == Technology::Default { surface_gdi::allocate() } else { surface_d2d::allocate() }
    }

    fn create_dc_target(&self, dpi: f32) -> Option<Box<dyn DcTarget>> {
        targets::create_dc_target(dpi)
    }

    fn paint_arrow(&self, helper: &CursorHelper, fill_colour: COLORREF, stroke_colour: COLORREF) -> bool {
        surface_d2d::paint_arrow(helper, fill_colour, stroke_colour)
    }
}
