use std::{fs, io, io::Read, path::PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{POINT, RECT};

const MIN: i32 = 80;
const MAX: i32 = 1600;
/// The preview may take the whole document area; the layout limits it to the window.
const MAX_PREVIEW: i32 = 10_000;
/// Width the source keeps while the preview is being widened.
const MIN_SOURCE: i32 = 160;
/// Dragging the preview's divider this close to the left edge hides the source.
const EXPAND_DISTANCE: i32 = 80;
/// Dropping it this close to the right edge closes the preview.
const CLOSE_DISTANCE: i32 = 40;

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
    /// The preview takes the whole document area where the pointer is now.
    pub expanded: bool,
}

impl Edge {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Markdown];

    pub fn index(self) -> usize {
        self as usize
    }

    fn max(self) -> i32 {
        if self == Self::Markdown { MAX_PREVIEW } else { MAX }
    }

    /// The widest a panel gets beside its neighbor, in pixels of the shared area.
    pub fn limit(self, available: i32, dpi: u32) -> i32 {
        if self == Self::Markdown {
            (available - crate::dpi::scale(MIN_SOURCE, dpi)).max(available / 2)
        } else {
            available / 2
        }
    }

    pub fn width(self, bounds: RECT, point: POINT, dpi: u32) -> i32 {
        let pixels = match self {
            Self::Left => point.x.saturating_sub(bounds.left),
            Self::Right | Self::Markdown => bounds.right.saturating_sub(point.x),
        };
        ((i64::from(pixels) * i64::from(crate::dpi::BASE_DPI)) / i64::from(dpi))
            .clamp(i64::from(MIN), i64::from(self.max())) as i32
    }
}

/// Where a preview divider dropped at `x` between `left` and `right` ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewDrop {
    Beside,
    Expanded,
    Closed,
}

pub(crate) fn preview_drop(left: i32, right: i32, x: i32, dpi: u32) -> PreviewDrop {
    if x - left < crate::dpi::scale(EXPAND_DISTANCE, dpi) {
        PreviewDrop::Expanded
    } else if right - x < crate::dpi::scale(CLOSE_DISTANCE, dpi) {
        PreviewDrop::Closed
    } else {
        PreviewDrop::Beside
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
        for (edge, width) in [
            (Edge::Left, &mut widths.left),
            (Edge::Right, &mut widths.right),
            (Edge::Markdown, &mut widths.markdown),
        ] {
            *width = width.filter(|width| (MIN..=edge.max()).contains(width));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_preview_passes_the_middle_and_snaps_to_both_edges() {
        assert_eq!(Edge::Right.limit(1000, 96), 500);
        assert_eq!(Edge::Markdown.limit(1000, 96), 840);
        // A narrow window keeps the shared half.
        assert_eq!(Edge::Markdown.limit(200, 96), 100);
        let bounds = RECT { left: 0, top: 0, right: 5000, bottom: 100 };
        assert_eq!(Edge::Right.width(bounds, POINT { x: 100, y: 0 }, 96), MAX);
        assert_eq!(Edge::Markdown.width(bounds, POINT { x: 100, y: 0 }, 96), 4900);

        assert_eq!(preview_drop(300, 1300, 370, 96), PreviewDrop::Expanded);
        assert_eq!(preview_drop(300, 1300, 390, 96), PreviewDrop::Beside);
        assert_eq!(preview_drop(300, 1300, 390, 192), PreviewDrop::Expanded);
        assert_eq!(preview_drop(300, 1300, 1270, 96), PreviewDrop::Closed);
    }
}
