use std::{fs, io, io::Read, path::PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{POINT, RECT};

const MIN: i32 = 80;
const MAX: i32 = 1600;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Widths {
    pub left: Option<i32>,
    pub right: Option<i32>,
    pub markdown: Option<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Left,
    Right,
    Markdown,
}

#[derive(Clone, Copy)]
pub(crate) struct Drag {
    pub edge: Edge,
    pub origin: i32,
    pub bounds: RECT,
    pub gap: RECT,
    pub width: Option<i32>,
}

impl Edge {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Markdown];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn width(self, bounds: RECT, point: POINT, dpi: u32) -> i32 {
        let pixels = match self {
            Self::Left => point.x.saturating_sub(bounds.left),
            Self::Right | Self::Markdown => bounds.right.saturating_sub(point.x),
        };
        ((i64::from(pixels) * i64::from(crate::dpi::BASE_DPI)) / i64::from(dpi))
            .clamp(i64::from(MIN), i64::from(MAX)) as i32
    }
}

impl Widths {
    pub fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        let Ok(file) = fs::File::open(path) else {
            return Self::default();
        };
        let mut bytes = Vec::new();
        if file.take(1025).read_to_end(&mut bytes).is_err() || bytes.len() > 1024 {
            return Self::default();
        }
        let mut widths: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        for width in [&mut widths.left, &mut widths.right, &mut widths.markdown] {
            *width = width.filter(|width| (MIN..=MAX).contains(width));
        }
        widths
    }

    pub fn get(self, edge: Edge) -> Option<i32> {
        match edge {
            Edge::Left => self.left,
            Edge::Right => self.right,
            Edge::Markdown => self.markdown,
        }
    }

    pub fn set(&mut self, edge: Edge, width: i32) {
        match edge {
            Edge::Left => self.left = Some(width),
            Edge::Right => self.right = Some(width),
            Edge::Markdown => self.markdown = Some(width),
        }
    }

    pub fn save(self, edge: Edge) -> io::Result<()> {
        let Some(path) = path() else { return Ok(()) };
        fs::create_dir_all(path.parent().expect("panel widths have a profile"))?;
        let target = crate::document::SaveTarget::capture(&path)?;
        let mut latest = Self::load();
        if let Some(width) = self.get(edge) {
            latest.set(edge, width);
        }
        crate::document::save_bytes(&path, &serde_json::to_vec(&latest)?, Some(&target))
    }
}

fn path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|profile| profile.join("panel-widths.json"))
}
