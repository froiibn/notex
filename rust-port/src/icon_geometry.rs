use std::collections::BTreeMap;

use quick_xml::{Reader, events::Event};

struct Shape {
    points: Vec<(f32, f32)>,
    polygon: bool,
    color: Option<u32>,
}

pub struct Icons(BTreeMap<String, Vec<Shape>>);

impl Icons {
    pub fn bundled() -> Self {
        let mut symbols = BTreeMap::<String, Vec<Shape>>::new();
        let mut reader = Reader::from_str(include_str!("../assets/icons.svg"));
        let mut name = String::new();
        loop {
            match reader.read_event().expect("read built-in SVG icons") {
                Event::Start(element) if element.name().as_ref() == "symbol" => {
                    let attribute = element
                        .try_get_attribute("id")
                        .unwrap()
                        .expect("SVG icon id");
                    name = attribute.value.into_owned();
                }
                Event::Empty(element)
                    if matches!(element.name().as_ref(), "polyline" | "polygon") =>
                {
                    let points = element
                        .try_get_attribute("points")
                        .unwrap()
                        .expect("SVG coordinates");
                    let points = points
                        .value
                        .split_ascii_whitespace()
                        .map(|point| {
                            let (x, y) = point.split_once(',').expect("SVG coordinate pair");
                            (
                                x.parse().expect("SVG x coordinate"),
                                y.parse().expect("SVG y coordinate"),
                            )
                        })
                        .collect();
                    let color = element.try_get_attribute("fill").unwrap().map(|value| {
                        u32::from_str_radix(value.value.strip_prefix('#').unwrap(), 16)
                            .expect("SVG fill color")
                    });
                    symbols.entry(name.clone()).or_default().push(Shape {
                        points,
                        polygon: element.name().as_ref() == "polygon",
                        color,
                    });
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Self(symbols)
    }

    /// Renders the bundled 24-unit SVG symbols to a premultiplied BGRA icon.
    /// The bundle uses round polylines and flat polygons only.
    ///
    /// Horizontal and vertical strokes are moved onto the pixel grid, and no stroke is
    /// narrower than one pixel. Scaled without this, a line of a small glyph (the caption
    /// buttons are 13 px at 100 %) falls between two pixel rows and shows as two pale rows.
    pub fn render(&self, name: &str, size: usize, color: u32, stroke: f32) -> Vec<u32> {
        let unit = size as f32 / 24.0;
        let width = (stroke * unit).max(1.0);
        // A stroke counts as one pixel wider only from 0.75 of a pixel on: 1.7 px is one
        // solid row with soft edges, 1.8 px two nearly solid rows.
        let whole = ((width + 0.25) as u32).max(1);
        let grid = Grid {
            offset: if whole % 2 == 1 { 0.5 } else { 0.0 },
            center: size as f32 / 2.0,
        };
        let symbol = self
            .0
            .get(name)
            .unwrap_or_else(|| panic!("Missing SVG icon {name}"));
        let (mut across, mut down) = (Vec::new(), Vec::new());
        for shape in symbol {
            for (at, &(x, y)) in shape.points.iter().enumerate() {
                if shape.straight(at) {
                    across.push((x * unit, grid.snap(x * unit)));
                    down.push((y * unit, grid.snap(y * unit)));
                }
            }
        }
        let (across, down) = (Axis::new(across), Axis::new(down));
        let shapes: Vec<Shape> = symbol
            .iter()
            .map(|shape| Shape {
                points: shape
                    .points
                    .iter()
                    .map(|&(x, y)| {
                        if shape.polygon {
                            (x * unit, y * unit)
                        } else {
                            (across.place(x * unit), down.place(y * unit))
                        }
                    })
                    .collect(),
                polygon: shape.polygon,
                color: shape.color,
            })
            .collect();
        let mut pixels = vec![0; size * size];
        for (at, pixel) in pixels.iter_mut().enumerate() {
            let x = at % size;
            let y = at / size;
            let mut red = 0;
            let mut green = 0;
            let mut blue = 0;
            let mut covered = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let sample = (
                        ((x * 4 + sx) as f32 + 0.5) / 4.0,
                        ((y * 4 + sy) as f32 + 0.5) / 4.0,
                    );
                    if let Some(shape) = shapes
                        .iter()
                        .rev()
                        .find(|shape| shape.contains(sample, width / 2.0))
                    {
                        let color = shape.color.unwrap_or(color);
                        covered += 1;
                        red += color >> 16 & 255;
                        green += color >> 8 & 255;
                        blue += color & 255;
                    }
                }
            }
            *pixel = ((covered * 255 + 8) / 16) << 24
                | ((red + 8) / 16) << 16
                | ((green + 8) / 16) << 8 | ((blue + 8) / 16);
        }
        pixels
    }
}

/// Where the center of a stroke lies on the pixel grid: on pixel centers for an odd
/// width, on pixel edges for an even one.
struct Grid {
    offset: f32,
    center: f32,
}

impl Grid {
    fn snap(&self, value: f32) -> f32 {
        let below = (value - self.offset).floor() + self.offset;
        let above = below + 1.0;
        let (down, up) = (value - below, above - value);
        // A tie goes toward the middle of the icon, so symmetric glyphs stay symmetric.
        if (down - up).abs() < 1e-3 {
            if value < self.center { above } else { below }
        } else if down < up {
            below
        } else {
            above
        }
    }
}

/// One axis of a glyph in pixels. The ends of horizontal and vertical strokes are on the
/// grid, in both coordinates, so a line that ends on another line still meets it. Every
/// other point moves with the grid points around it, the way hinted fonts interpolate
/// untouched points, so the rounded corner between two straight lines stays in place.
/// A glyph without straight lines (a curve, a diagonal) keeps its geometry.
struct Axis(Vec<(f32, f32)>);

impl Axis {
    fn new(mut anchors: Vec<(f32, f32)>) -> Self {
        anchors.sort_by(|a, b| a.0.total_cmp(&b.0));
        anchors.dedup_by(|a, b| a.0 == b.0);
        Self(anchors)
    }

    fn place(&self, value: f32) -> f32 {
        let (Some(&first), Some(&last)) = (self.0.first(), self.0.last()) else {
            return value;
        };
        if value <= first.0 {
            return value + first.1 - first.0;
        }
        if value >= last.0 {
            return value + last.1 - last.0;
        }
        let above = self.0.partition_point(|&(at, _)| at < value);
        let ((low, low_to), (high, high_to)) = (self.0[above - 1], self.0[above]);
        if high == value {
            return high_to;
        }
        low_to + (high_to - low_to) * (value - low) / (high - low)
    }
}

impl Shape {
    /// Whether the point ends a horizontal or vertical stroke segment.
    fn straight(&self, at: usize) -> bool {
        let (x, y) = self.points[at];
        !self.polygon
            && [at.checked_sub(1), Some(at + 1)]
                .into_iter()
                .flatten()
                .filter_map(|index| self.points.get(index))
                .any(|&(nx, ny)| nx == x || ny == y)
    }

    fn contains(&self, (x, y): (f32, f32), radius: f32) -> bool {
        if self.polygon {
            let mut inside = false;
            let edges = self.points.iter().zip(self.points.iter().cycle().skip(1));
            for (&(ax, ay), &(bx, by)) in edges {
                if (ay > y) != (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay) {
                    inside = !inside;
                }
            }
            return inside;
        }
        self.points.windows(2).any(|edge| {
            let [(ax, ay), (bx, by)] = [edge[0], edge[1]];
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let projection = if length > 0.0 {
                (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (px, py) = (x - ax - dx * projection, y - ay - dy * projection);
            px * px + py * py <= radius * radius
        })
    }
}

#[allow(dead_code)] // The application uses the output embedded by build.rs.
pub fn brand_icon() -> Vec<u8> {
    // Generated directly from the approved PNG. No build-time image tools needed.
    include_bytes!("../assets/notex-icon-graffiti.ico").to_vec()
}

#[cfg(test)]
mod tests {
    use super::Icons;

    fn alpha(pixels: &[u32]) -> Vec<u32> {
        pixels.iter().map(|pixel| pixel >> 24).collect()
    }

    // Sizes of the caption and menu buttons at 100 %, 125 %, 150 %, 175 % and 200 %.
    #[test]
    fn straight_strokes_of_small_glyphs_cover_whole_pixels() {
        let icons = Icons::bundled();
        for (name, sizes) in [
            ("minimize", [13, 16, 20, 23, 26]),
            ("maximize", [13, 16, 20, 23, 26]),
            ("restore", [13, 16, 20, 23, 26]),
            ("lucide-panel-left", [16, 20, 24, 28, 32]),
        ] {
            for size in sizes {
                let alpha = alpha(&icons.render(name, size, 0xffffff, 1.7));
                // A line between two pixel rows drew two rows at half strength or more
                // and few opaque pixels. Soft edges below half strength are fine.
                let solid = alpha.iter().filter(|&&value| value == 255).count();
                let blurred = alpha.iter().filter(|&&value| (128..255).contains(&value)).count();
                assert!(solid >= blurred, "{name} at {size} px: {solid} solid, {blurred} blurred pixels");
            }
        }
    }

    #[test]
    fn snapping_keeps_symmetric_glyphs_symmetric() {
        let icons = Icons::bundled();
        for name in ["minimize", "maximize", "close"] {
            for size in 12..=32 {
                let alpha = alpha(&icons.render(name, size, 0xffffff, 1.7));
                for row in alpha.chunks(size) {
                    let mirrored: Vec<u32> = row.iter().rev().copied().collect();
                    assert_eq!(row, mirrored.as_slice(), "{name} at {size} px");
                }
            }
        }
    }
}
