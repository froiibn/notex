// Arrow geometry for Scintilla's native wrapped-line indicators.
// Copyright 1998-2014 by Neil Hodgson. See ../../scintilla/License.txt.

#[repr(C)]
struct Geometry {
    stroke: f64,
    points: [[f64; 2]; 7],
}

#[unsafe(no_mangle)]
extern "C" fn notex_wrap_marker_geometry(
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    is_end: bool,
    draws_final_pixel: bool,
) -> Geometry {
    let width = right - left;
    let height = bottom - top;
    let stroke = (width / 6.0).floor();
    let gap = 1.0;
    let body_width = width - gap - stroke;
    let origin = if is_end { left } else { right - stroke };
    let direction = if is_end { 1.0 } else { -1.0 };
    let step = (height / 5.0).floor();
    let center = (height / 2.0).floor() + step;
    let half_stroke = stroke / 2.0;
    let final_pixel = if draws_final_pixel { 0.0 } else { 1.0 };
    let at = |x, y| [origin + direction * x + half_stroke, top + y + half_stroke];

    Geometry {
        stroke,
        points: [
            at(gap + step, center - step),
            at(gap, center),
            at(gap + step + final_pixel, center + step + final_pixel),
            at(gap, center),
            at(gap + body_width, center),
            at(gap + body_width, center - 2.0 * step),
            at(gap, center - 2.0 * step),
        ],
    }
}
