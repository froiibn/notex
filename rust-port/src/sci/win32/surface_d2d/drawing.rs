//! Shapes and images of SurfaceD2D.cxx.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_FIGURE_BEGIN, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Geometry, ID2D1GeometrySink, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1StrokeStyle, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_BITMAP_PROPERTIES,
    D2D1_CAP_STYLE, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_SQUARE, D2D1_DASH_STYLE_SOLID, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_EXTEND_MODE_WRAP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_MITER, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use super::{colour_f, d2d_point, rect_f, SurfaceD2d};
use crate::sci::geometry::{cpp_min, ColourStop, FillStroke, PRectangle, Point, Stroke, XYPosition};
use crate::sci::surface::{ends, Ends, GradientOptions, Surface};
use crate::sci::xpm::RgbaImage;

/// Lines without a style of their own.
const PLAIN: Option<&ID2D1StrokeStyle> = None;

/// `RectangleInset`.
const fn inset(rect: D2D_RECT_F, inset: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: rect.left + inset, top: rect.top + inset, right: rect.right - inset, bottom: rect.bottom - inset }
}

const fn rounded(rect: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
}

fn circle(centre: Point, radius: XYPosition) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: d2d_point!(centre), radiusX: radius as f32, radiusY: radius as f32 }
}

/// The half circle at an end of a stadium, as the sink expects it: counter clockwise.
fn half_circle(end: Point, radius: f32) -> D2D1_ARC_SEGMENT {
    D2D1_ARC_SEGMENT {
        point: d2d_point!(end),
        size: D2D_SIZE_F { width: radius, height: radius },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
        arcSize: D2D1_ARC_SIZE_SMALL,
    }
}

/// `StrokeStyleCreate` for solid lines with mitred corners.
fn solid_stroke(target: &ID2D1RenderTarget, cap: D2D1_CAP_STYLE) -> Option<ID2D1StrokeStyle> {
    let properties = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: cap,
        endCap: cap,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_MITER,
        miterLimit: 4.0,
        dashStyle: D2D1_DASH_STYLE_SOLID,
        dashOffset: 0.0,
    };
    unsafe { target.GetFactory().ok()?.CreateStrokeStyle(&properties, None) }.ok()
}

/// `GeometryCreate` and `GeometrySinkCreate`: a shape that `outline` draws.
pub(super) fn path(target: &ID2D1RenderTarget, outline: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry> {
    unsafe {
        let geometry = target.GetFactory().ok()?.CreatePathGeometry().ok()?;
        let sink = geometry.Open().ok()?;
        outline(&sink);
        sink.Close().ok()?;
        Some(geometry)
    }
}

/// `GeometricFigure`: lines from point to point, closed when the shape is filled.
fn figure(target: &ID2D1RenderTarget, pts: &[Point], begin: D2D1_FIGURE_BEGIN) -> Option<ID2D1PathGeometry> {
    let (&first, others) = pts.split_first()?;
    path(target, |sink| unsafe {
        sink.BeginFigure(d2d_point!(first), begin);
        for &pt in others {
            sink.AddLine(d2d_point!(pt));
        }
        sink.EndFigure(if begin == D2D1_FIGURE_BEGIN_FILLED { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
    })
}

impl SurfaceD2d {
    pub(super) fn stroke_line(&mut self, start: Point, end: Point, stroke: Stroke) {
        if let Some((target, brush)) = self.with_brush(stroke.colour)
            && let Some(style) = solid_stroke(target, D2D1_CAP_STYLE_SQUARE)
        {
            unsafe { target.DrawLine(d2d_point!(start), d2d_point!(end), brush, stroke.width_f(), &style) };
        }
    }

    pub(super) fn stroke_poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        if pts.len() > 1
            && let Some((target, brush)) = self.with_brush(stroke.colour)
            && let Some(geometry) = figure(target, pts, D2D1_FIGURE_BEGIN_HOLLOW)
            && let Some(style) = solid_stroke(target, D2D1_CAP_STYLE_ROUND)
        {
            unsafe { target.DrawGeometry(&geometry, brush, stroke.width_f(), &style) };
        }
    }

    pub(super) fn paint_polygon(&mut self, pts: &[Point], fill_stroke: FillStroke) {
        if let Some(geometry) = self.target.as_ref().and_then(|target| figure(target, pts, D2D1_FIGURE_BEGIN_FILLED)) {
            self.paint_geometry(&geometry, fill_stroke);
        }
    }

    fn paint_geometry(&mut self, geometry: &ID2D1Geometry, fill_stroke: FillStroke) {
        if let Some((target, brush)) = self.with_brush(fill_stroke.fill.colour) {
            unsafe { target.FillGeometry(geometry, brush, None) };
        }
        if let Some((target, brush)) = self.with_brush(fill_stroke.stroke.colour) {
            unsafe { target.DrawGeometry(geometry, brush, fill_stroke.stroke.width_f(), PLAIN) };
        }
    }

    pub(super) fn paint_square_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        let rect = rect_f(rc);
        let stroke_width = fill_stroke.stroke.width_f();
        if let Some((target, brush)) = self.with_brush(fill_stroke.fill.colour) {
            unsafe { target.FillRectangle(&inset(rect, stroke_width), brush) };
        }
        if let Some((target, brush)) = self.with_brush(fill_stroke.stroke.colour) {
            unsafe { target.DrawRectangle(&inset(rect, stroke_width / 2.0), brush, stroke_width, PLAIN) };
        }
    }

    /// A rounded rectangle inside an outline, each with its own rectangle and corners.
    fn paint_rounded(&mut self, inside: &D2D1_ROUNDED_RECT, outline: &D2D1_ROUNDED_RECT, fill_stroke: FillStroke) {
        if let Some((target, brush)) = self.with_brush(fill_stroke.fill.colour) {
            unsafe { target.FillRoundedRectangle(inside, brush) };
        }
        if let Some((target, brush)) = self.with_brush(fill_stroke.stroke.colour) {
            unsafe { target.DrawRoundedRectangle(outline, brush, fill_stroke.stroke.width_f(), PLAIN) };
        }
    }

    pub(super) fn stroke_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        if let Some((target, brush)) = self.with_brush(stroke.colour) {
            unsafe { target.DrawRectangle(&rect_f(rc.inset(stroke.width / 2.0)), brush, stroke.width_f(), PLAIN) };
        }
    }

    pub(super) fn fill_with_pattern(&mut self, rc: PRectangle, surface_pattern: &mut dyn Surface) {
        const PROPERTIES: D2D1_BITMAP_BRUSH_PROPERTIES = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        if let Some(target) = &self.target
            && let Some(pattern) = Self::from_surface(surface_pattern).and_then(|surface| surface.bitmap_target.as_ref())
        {
            unsafe {
                if let Ok(bitmap) = pattern.GetBitmap()
                    && let Ok(brush) = target.CreateBitmapBrush(&bitmap, Some(&PROPERTIES), None)
                {
                    target.FillRectangle(&rect_f(rc), &brush);
                }
            }
        }
    }

    pub(super) fn paint_rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        let min_dimension = cpp_min(rc.width(), rc.height()) as f32 / 2.0;
        let radius = cpp_min(4.0, min_dimension);
        if fill_stroke.fill.colour == fill_stroke.stroke.colour {
            if let Some((target, brush)) = self.with_brush(fill_stroke.fill.colour) {
                unsafe { target.FillRoundedRectangle(&rounded(rect_f(rc), radius), brush) };
            }
        } else {
            self.paint_rounded(&rounded(rect_f(rc.inset(1.0)), radius - 1.0), &rounded(rect_f(rc.inset(0.5)), radius), fill_stroke);
        }
    }

    pub(super) fn paint_alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        if corner_size == 0.0 {
            // When corner size is zero, draw square rectangle to prevent blurry pixels at corners
            self.paint_square_rectangle(rc, fill_stroke);
        } else {
            let rect = rect_f(rc);
            let stroke_width = fill_stroke.stroke.width_f();
            let radius = corner_size as f32;
            self.paint_rounded(&rounded(inset(rect, stroke_width), radius - 1.0), &rounded(inset(rect, stroke_width / 2.0), radius), fill_stroke);
        }
    }

    pub(super) fn fill_gradient(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        let Some(target) = &self.target else {
            return;
        };
        let end = match options {
            GradientOptions::LeftToRight => Point::new(rc.right, rc.top),
            GradientOptions::TopToBottom => Point::new(rc.left, rc.bottom),
        };
        let properties = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: d2d_point!(Point::new(rc.left, rc.top)), endPoint: d2d_point!(end) };
        let stops: Vec<_> = stops.iter().map(|stop| D2D1_GRADIENT_STOP { position: stop.position as f32, color: colour_f(stop.colour) }).collect();
        unsafe {
            if let Ok(stops) = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                && let Ok(brush) = target.CreateLinearGradientBrush(&properties, None, &stops)
            {
                target.FillRectangle(&rect_f(PRectangle::new(rc.left.round(), rc.top, rc.right.round(), rc.bottom)), &brush);
            }
        }
    }

    /// `DrawRGBAImage`: an image in the middle of a rectangle that is larger.
    pub(super) fn draw_image(&mut self, mut rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        let Some(target) = &self.target else {
            return;
        };
        let (Ok(pixel_width), Ok(pixel_height)) = (u32::try_from(width), u32::try_from(height)) else {
            return;
        };
        let count = pixel_width as usize * pixel_height as usize;
        if count == 0 || pixels_image.len() / RgbaImage::BYTES_PER_PIXEL < count {
            return;
        }
        let (width, height) = (XYPosition::from(width), XYPosition::from(height));
        if rc.width() > width {
            rc.left += ((rc.width() - width) / 2.0).floor();
        }
        rc.right = rc.left + width;
        if rc.height() > height {
            rc.top += ((rc.height() - height) / 2.0).floor();
        }
        rc.bottom = rc.top + height;

        let mut image = vec![0; RgbaImage::BYTES_PER_PIXEL * count];
        RgbaImage::bgra_from_rgba(&mut image, pixels_image, count);
        let size = D2D_SIZE_U { width: pixel_width, height: pixel_height };
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 72.0,
            dpiY: 72.0,
        };
        unsafe {
            if let Ok(bitmap) = target.CreateBitmap(size, Some(image.as_ptr().cast()), pixel_width * RgbaImage::BYTES_PER_PIXEL as u32, &properties) {
                target.DrawBitmap(&bitmap, Some(&rect_f(rc)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    pub(super) fn paint_ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        let centre = rc.centre();
        let radius = rc.width() / 2.0;
        let stroke = fill_stroke.stroke;
        if let Some((target, brush)) = self.with_brush(fill_stroke.fill.colour) {
            unsafe { target.FillEllipse(&circle(centre, radius - stroke.width), brush) };
        }
        if let Some((target, brush)) = self.with_brush(stroke.colour) {
            unsafe { target.DrawEllipse(&circle(centre, radius - stroke.width / 2.0), brush, stroke.width_f(), PLAIN) };
        }
    }

    pub(super) fn paint_stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, ends: Ends) {
        if rc.width() < rc.height() {
            // Can't draw nice ends so just draw a rectangle
            self.paint_square_rectangle(rc, fill_stroke);
            return;
        }
        let stroke_width = fill_stroke.stroke.width_f();
        let radius = (rc.height() / 2.0) as f32;
        let radius_fill = radius - stroke_width;
        if ends == Ends(ends::SEMI_CIRCLES) {
            let rect = rect_f(rc);
            self.paint_rounded(&rounded(inset(rect, stroke_width), radius_fill), &rounded(inset(rect, stroke_width / 2.0), radius), fill_stroke);
            return;
        }

        // The middle of the outline, and where its ends begin
        let half_stroke = XYPosition::from(stroke_width / 2.0);
        let outline = rc.inset(half_stroke);
        let inner_left = rc.left + XYPosition::from(radius) + half_stroke;
        let inner_right = rc.right - XYPosition::from(radius) - half_stroke;
        let middle = rc.centre().y;
        let geometry = self.target.as_ref().and_then(|target| {
            path(target, |sink| unsafe {
                let begin = |x, y| sink.BeginFigure(d2d_point!(Point::new(x, y)), D2D1_FIGURE_BEGIN_FILLED);
                let line_to = |x, y| sink.AddLine(d2d_point!(Point::new(x, y)));
                match ends.0 & 0xf {
                    ends::LEFT_FLAT => {
                        begin(outline.left, outline.top);
                        line_to(outline.left, outline.bottom);
                    }
                    ends::LEFT_ANGLE => {
                        begin(inner_left, outline.top);
                        line_to(outline.left, middle);
                        line_to(inner_left, outline.bottom);
                    }
                    _ => {
                        begin(inner_left, outline.top);
                        sink.AddArc(&half_circle(Point::new(inner_left, outline.bottom), radius_fill));
                    }
                }
                match ends.0 & 0xf0 {
                    ends::RIGHT_FLAT => {
                        line_to(outline.right, outline.bottom);
                        line_to(outline.right, outline.top);
                    }
                    ends::RIGHT_ANGLE => {
                        line_to(inner_right, outline.bottom);
                        line_to(outline.right, middle);
                        line_to(inner_right, outline.top);
                    }
                    _ => {
                        line_to(inner_right, outline.bottom);
                        sink.AddArc(&half_circle(Point::new(inner_right, outline.top), radius_fill));
                    }
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            })
        });
        if let Some(geometry) = geometry {
            self.paint_geometry(&geometry, fill_stroke);
        }
    }

    pub(super) fn copy_from(&mut self, rc: PRectangle, from: Point, surface_source: &mut dyn Surface) {
        if let Some(target) = &self.target
            && let Some(source) = Self::from_surface(surface_source).and_then(|surface| surface.bitmap_target.as_ref())
            && let Ok(bitmap) = unsafe { source.GetBitmap() }
        {
            let source = rect_f(PRectangle::new(from.x, from.y, from.x + rc.width(), from.y + rc.height()));
            unsafe { target.DrawBitmap(&bitmap, Some(&rect_f(rc)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&source)) };
        }
    }
}
