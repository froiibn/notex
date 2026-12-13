//! The reverse arrow of PlatWin.cxx, drawn with smooth edges.

use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED};
use windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle;
use windows_sys::Win32::Foundation::{COLORREF, RECT};

use super::targets::create_bitmap_target;
use super::{colour_f, d2d_point, drawing};
use crate::sci::geometry::{ColourRGBA, Point};
use crate::sci::win32::cursor::CursorHelper;
use crate::sci::win32::DcTarget;

/// `CursorHelper::DrawD2D`: the painter for `cursor::load_reverse_arrow_cursor`.
pub fn paint_arrow(helper: &CursorHelper, fill_colour: COLORREF, stroke_colour: COLORREF) -> bool {
    draw(helper, fill_colour, stroke_colour).unwrap_or(false)
}

fn draw(helper: &CursorHelper, fill_colour: COLORREF, stroke_colour: COLORREF) -> Option<bool> {
    let bitmap_target = create_bitmap_target(0.0)?;
    let (width, height) = helper.size();
    if !bitmap_target.bind_dc(helper.dc(), &RECT { left: 0, top: 0, right: width, bottom: height }) {
        return None;
    }
    let target = &bitmap_target.0;
    let scale = helper.scale();
    let [first, others @ ..] = CursorHelper::ARROW.map(|[x, y]| d2d_point!(Point::new((x * scale).into(), (y * scale).into())));
    let geometry = drawing::path(target, |sink| unsafe {
        sink.BeginFigure(first, D2D1_FIGURE_BEGIN_FILLED);
        for point in others {
            sink.AddLine(point);
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    })?;
    bitmap_target.begin_draw();
    unsafe {
        let brush = |colour| target.CreateSolidColorBrush(&colour_f(ColourRGBA::from_rgb(colour as i32)), None);
        if let Ok(brush) = brush(fill_colour) {
            target.FillGeometry(&geometry, &brush, None);
        }
        if let Ok(brush) = brush(stroke_colour) {
            target.DrawGeometry(&geometry, &brush, scale, None::<&ID2D1StrokeStyle>);
        }
    }
    Some(bitmap_target.end_draw())
}
