use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{POINT, RECT};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    LeftRight,
    TopBottom,
    RightLeft,
    BottomTop,
}

impl Direction {
    pub fn horizontal(self) -> bool {
        matches!(self, Self::TopBottom | Self::BottomTop)
    }

    pub fn rotate(self, clockwise: bool) -> Self {
        match (self, clockwise) {
            (Self::LeftRight, true) | (Self::RightLeft, false) => Self::TopBottom,
            (Self::TopBottom, true) | (Self::BottomTop, false) => Self::RightLeft,
            (Self::RightLeft, true) | (Self::LeftRight, false) => Self::BottomTop,
            (Self::BottomTop, true) | (Self::TopBottom, false) => Self::LeftRight,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::LeftRight => "left_right",
            Self::TopBottom => "top_bottom",
            Self::RightLeft => "right_left",
            Self::BottomTop => "bottom_top",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value {
            "top_bottom" => Self::TopBottom,
            "right_left" => Self::RightLeft,
            "bottom_top" => Self::BottomTop,
            _ => Self::LeftRight,
        }
    }

    pub fn layout(self, area: RECT, thickness: i32, ratio: u16) -> Layout {
        let (mut first, mut second, mut gap) = (area, area, area);
        if self.horizontal() {
            let length = (area.bottom - area.top).max(0);
            let thickness = length.min(thickness);
            first.bottom = area.top + (length - thickness) * i32::from(ratio) / 1000;
            second.top = first.bottom + thickness;
            gap.top = first.bottom;
            gap.bottom = second.top;
        } else {
            let length = (area.right - area.left).max(0);
            let thickness = length.min(thickness);
            first.right = area.left + (length - thickness) * i32::from(ratio) / 1000;
            second.left = first.right + thickness;
            gap.left = first.right;
            gap.right = second.left;
        }
        if matches!(self, Self::RightLeft | Self::BottomTop) {
            std::mem::swap(&mut first, &mut second);
        }
        Layout {
            area,
            gap,
            panes: [first, second],
        }
    }

    pub fn drag_ratio(self, layout: Layout, point: POINT) -> u16 {
        let (position, start, end, thickness) = if self.horizontal() {
            (
                point.y,
                layout.area.top,
                layout.area.bottom,
                layout.gap.bottom - layout.gap.top,
            )
        } else {
            (
                point.x,
                layout.area.left,
                layout.area.right,
                layout.gap.right - layout.gap.left,
            )
        };
        let available = (end - start - thickness).max(1);
        let offset = (position - start - thickness / 2).clamp(0, available);
        ((offset * 1000 / available).clamp(150, 850)) as u16
    }
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub area: RECT,
    pub gap: RECT,
    pub panes: [RECT; 2],
}

impl Layout {
    pub fn hits(self, point: POINT) -> bool {
        (self.gap.left..self.gap.right).contains(&point.x)
            && (self.gap.top..self.gap.bottom).contains(&point.y)
    }
}
