//! The shapes that SurfaceGDI.cxx draws into a bitmap first and then blends with what is
//! below: translucent rectangles, gradients and images.

use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{FrameRect, GdiAlphaBlend, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC};

use super::SurfaceGdi;
use crate::sci::geometry::{trunc_i32, ColourRGBA, ColourStop, FillStroke, PRectangle, XYPosition};
use crate::sci::surface::GradientOptions;
use crate::sci::win32::bitmap::GdiBitMap;
use crate::sci::win32::{rect_from_prectangle, size_of_rect};
use crate::sci::xpm::RgbaImage;

/// `mergeAlpha`.
const MERGE_ALPHA: BLENDFUNCTION =
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };

/// `dwordMultiplied`: a BGRA pixel with its alpha multiplied in.
fn premultiplied(colour: ColourRGBA) -> u32 {
    let colour = colour.as_integer() as u32;
    let alpha = colour >> 24;
    let component = |shift: u32| (colour >> shift & 0xFF) * alpha / 255;
    (alpha << 24) | (component(0) << 16) | (component(8) << 8) | component(16)
}

/// `DIBSection`: a bitmap of BGRA pixels, the top row first.
struct DibSection {
    bitmap: GdiBitMap,
    width: usize,
    height: usize,
}

impl DibSection {
    /// None when there is no such bitmap, as for any size of 0 or less.
    fn new(hdc: HDC, size: SIZE) -> Option<Self> {
        let side = |length: i32| usize::try_from(length).ok().filter(|&length| length != 0);
        let (width, height) = (side(size.cx)?, side(size.cy)?);
        let mut bitmap = GdiBitMap::default();
        // A negative height makes the bitmap start from the top.
        bitmap.create(hdc, size.cx, -size.cy);
        (bitmap.is_valid() && !bitmap.pixels().is_null()).then_some(Self { bitmap, width, height })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the bitmap has this many pixels of 32 bits and lives as long as `self`.
        // GDI draws nothing into it, so there is nothing pending.
        unsafe { std::slice::from_raw_parts_mut(self.bitmap.pixels(), self.width * self.height) }
    }

    fn rows(&mut self) -> std::slice::ChunksExactMut<'_, u32> {
        let width = self.width;
        self.pixels().chunks_exact_mut(width)
    }

    /// `SetSymmetric`: plot a point symmetrically to all 4 quadrants.
    fn set_symmetric(&mut self, x: usize, y: usize, value: u32) {
        let (width, height) = (self.width, self.height);
        let pixels = self.pixels();
        for y in [y, height - 1 - y] {
            for x in [x, width - 1 - x] {
                pixels[y * width + x] = value;
            }
        }
    }
}

/// `GradientValue`.
fn gradient_value(stops: &[ColourStop], proportion: XYPosition) -> ColourRGBA {
    for pair in stops.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if (proportion >= start.position) && (proportion <= end.position) {
            let proportion_in_pair = (proportion - start.position) / (end.position - start.position);
            return start.colour.mixed_with_proportion(end.colour, proportion_in_pair);
        }
    }
    // The stops should cover every proportion, but for a single pixel it is not a number.
    ColourRGBA::default()
}

impl SurfaceGdi {
    /// `AlphaRectangle`. The width of the stroke is not used, as in the original.
    pub(super) fn blend_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        const VAL_EMPTY: u32 = 0;

        let rcw = rect_from_prectangle(rc);
        let size = size_of_rect(rcw);
        if size.cx <= 0 {
            self.brush_colour(fill_stroke.stroke.colour);
            unsafe { FrameRect(self.hdc, &rcw, self.brush.object) };
            return;
        }
        let Some(mut section) = DibSection::new(self.hdc, size) else {
            return;
        };
        // Ensure not distorted too much by corners when small
        let corner = trunc_i32(corner_size).min(size.cx.min(size.cy) / 2 - 2);
        let corner = usize::try_from(corner).unwrap_or(0);
        let val_fill = premultiplied(fill_stroke.fill.colour);
        let val_outline = premultiplied(fill_stroke.stroke.colour);

        // Draw a framed rectangle
        let (right, bottom) = (section.width - 1, section.height - 1);
        for (y, row) in section.rows().enumerate() {
            if y == 0 || y == bottom {
                row.fill(val_outline);
            } else {
                row.fill(val_fill);
                row[0] = val_outline;
                row[right] = val_outline;
            }
        }

        // Make the corners transparent
        for c in 0..corner {
            for x in 0..=c {
                section.set_symmetric(x, c - x, VAL_EMPTY);
            }
        }

        // Draw the corner frame pieces
        for x in 1..corner {
            section.set_symmetric(x, corner - x, val_outline);
        }

        self.alpha_blend([rcw.left, rcw.top, size.cx, size.cy], &section);
    }

    /// `GradientRectangle`.
    pub(super) fn blend_gradient(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        let rcw = rect_from_prectangle(rc);
        let size = size_of_rect(rcw);
        let Some(mut section) = DibSection::new(self.hdc, size) else {
            return;
        };
        // The pixel this far into the length of the rectangle
        let value = |at: usize, length: XYPosition| premultiplied(gradient_value(stops, at as XYPosition / (length - 1.0)));
        if options == GradientOptions::TopToBottom {
            for (y, row) in section.rows().enumerate() {
                row.fill(value(y, rc.height()));
            }
        } else {
            let columns: Vec<u32> = (0..section.width).map(|x| value(x, rc.width())).collect();
            for row in section.rows() {
                row.copy_from_slice(&columns);
            }
        }
        self.alpha_blend([rcw.left, rcw.top, size.cx, size.cy], &section);
    }

    /// `DrawRGBAImage`: in the middle of the rectangle where that is larger than the image,
    /// or else from its left and top.
    pub(super) fn blend_image(&mut self, mut rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        if rc.width() > 0.0 {
            let (image_width, image_height) = (XYPosition::from(width), XYPosition::from(height));
            if rc.width() > image_width {
                rc.left += ((rc.width() - image_width) / 2.0).floor();
            }
            rc.right = rc.left + image_width;
            if rc.height() > image_height {
                rc.top += ((rc.height() - image_height) / 2.0).floor();
            }
            rc.bottom = rc.top + image_height;

            let Some(mut section) = DibSection::new(self.hdc, SIZE { cx: width, cy: height }) else {
                return;
            };
            let count = section.width * section.height;
            if pixels_image.len() / RgbaImage::BYTES_PER_PIXEL < count {
                return;
            }
            let pixels = section.pixels();
            // SAFETY: the same memory as bytes, of which four are a pixel.
            let bytes = unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast(), size_of_val(pixels)) };
            RgbaImage::bgra_from_rgba(bytes, pixels_image, count);
            // Where the rectangle starts between pixels, its size may come out a little
            // below that of the image, which is then drawn one pixel smaller.
            let place = [rc.left, rc.top, rc.width(), rc.height()].map(trunc_i32);
            self.alpha_blend(place, &section);
        }
    }

    /// Blend the whole of a bitmap into a place: its left, top, width and height.
    fn alpha_blend(&self, [left, top, width, height]: [i32; 4], section: &DibSection) {
        let (source_width, source_height) = (section.width as i32, section.height as i32);
        unsafe { GdiAlphaBlend(self.hdc, left, top, width, height, section.bitmap.dc(), 0, 0, source_width, source_height, MERGE_ALPHA) };
    }
}
