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
    pub fn render(&self, name: &str, size: usize, color: u32, stroke: f32) -> Vec<u32> {
        let shapes = self
            .0
            .get(name)
            .unwrap_or_else(|| panic!("Missing SVG icon {name}"));
        let mut pixels = vec![0; size * size];
        let step = 24.0 / (size as f32 * 4.0);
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
                        (x * 4 + sx) as f32 * step + step / 2.0,
                        (y * 4 + sy) as f32 * step + step / 2.0,
                    );
                    if let Some(shape) = shapes
                        .iter()
                        .rev()
                        .find(|shape| shape.contains(sample, stroke / 2.0))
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

impl Shape {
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
