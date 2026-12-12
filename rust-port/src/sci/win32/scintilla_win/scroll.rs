//! The scroll bars of the window.

use windows_sys::Win32::UI::Controls::SetScrollInfo;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetScrollInfo, GetWindowLongW, GWL_STYLE, SB_BOTTOM, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
    SB_VERT, SCROLLBAR_CONSTANTS, SCROLLINFO, SCROLLINFO_MASK, SIF_ALL, SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, WS_VISIBLE,
};

use super::ScintillaWin;
use crate::sci::geometry::trunc_i32;
use crate::sci::Line;

/// `HorizontalScrollRange`.
struct HorizontalScrollRange {
    page_width: i32,
    document_width: i32,
}

/// A request for the parts of a scroll bar in `mask`.
fn scroll_info(mask: SCROLLINFO_MASK) -> SCROLLINFO {
    SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: mask, ..Default::default() }
}

impl ScintillaWin {
    /// `IsVisible`.
    fn is_visible(&self) -> bool {
        unsafe { GetWindowLongW(self.main_hwnd(), GWL_STYLE) as u32 & WS_VISIBLE != 0 }
    }

    fn get_scroll_info(&self, bar: SCROLLBAR_CONSTANTS, info: &mut SCROLLINFO) -> bool {
        unsafe { GetScrollInfo(self.main_hwnd(), bar, info) != 0 }
    }

    /// May show or hide the bar, which sends WM_SIZE before it returns.
    fn set_scroll_info(&self, bar: SCROLLBAR_CONSTANTS, info: &SCROLLINFO) {
        unsafe { SetScrollInfo(self.main_hwnd(), bar, info, 1) };
    }

    /// `ChangeScrollPos`: change the scroll position but avoid repaint if changing to same
    /// value.
    pub(super) fn change_scroll_pos(&self, bar: SCROLLBAR_CONSTANTS, pos: isize) {
        if !self.is_visible() {
            return;
        }
        let mut info = scroll_info(SIF_POS);
        self.get_scroll_info(bar, &mut info);
        if info.nPos as isize != pos {
            self.base.dwell_end(true);
            info.nPos = pos as i32;
            self.set_scroll_info(bar, &info);
        }
    }

    /// The override of `SetVerticalScrollPos`.
    pub(super) fn show_vertical_position(&self) {
        self.base.base_set_vertical_scroll_pos();
        self.change_scroll_pos(SB_VERT, self.base.top_line.get());
    }

    /// The override of `SetHorizontalScrollPos`.
    pub(super) fn show_horizontal_position(&self) {
        let x_offset = self.base.model().x_offset;
        self.change_scroll_pos(SB_HORZ, x_offset as isize);
    }

    /// `ChangeScrollRange`. Whether it was another.
    fn change_scroll_range(&self, bar: SCROLLBAR_CONSTANTS, max: i32, page: u32) -> bool {
        let mut info = scroll_info(SIF_PAGE | SIF_RANGE);
        self.get_scroll_info(bar, &mut info);
        if info.nMin == 0 && info.nMax == max && info.nPage == page {
            return false;
        }
        info.nMin = 0;
        info.nMax = max;
        info.nPage = page;
        self.set_scroll_info(bar, &info);
        true
    }

    /// `HorizontalScrollToClamped`.
    pub(super) fn horizontal_scroll_to_clamped(&self, x_pos: i32) {
        let range = self.get_horizontal_scroll_range();
        // The page is never wider than the document by more than the 1 that is added
        self.base.horizontal_scroll_to(x_pos.min(range.document_width.wrapping_sub(range.page_width).wrapping_add(1)).max(0));
    }

    /// `GetHorizontalScrollRange`.
    fn get_horizontal_scroll_range(&self) -> HorizontalScrollRange {
        let mut page_width = trunc_i32(self.base.get_text_rectangle().width());
        let document_width = self.base.scroll_width.get().max(page_width.wrapping_sub(1)).max(0);
        if !self.base.horizontal_scroll_bar_visible.get() || self.base.wrapping() {
            page_width = document_width.wrapping_add(1);
        }
        HorizontalScrollRange { page_width, document_width }
    }

    /// The override of `ModifyScrollBars`.
    pub(super) fn show_scroll_ranges(&self, n_max: Line, mut n_page: Line) -> bool {
        if !self.is_visible() {
            return false;
        }

        let vert_end_preferred = n_max;
        if !self.base.vertical_scroll_bar_visible.get() {
            n_page = vert_end_preferred + 1;
        }
        let mut modified = self.change_scroll_range(SB_VERT, vert_end_preferred as i32, n_page as u32);
        let range = self.get_horizontal_scroll_range();
        if self.change_scroll_range(SB_HORZ, range.document_width, range.page_width as u32) {
            modified = true;
            if self.base.scroll_width.get() < range.page_width {
                self.base.horizontal_scroll_to(0);
            }
        }
        modified
    }

    /// `ScrollMessage`: WM_VSCROLL.
    pub(super) fn scroll_message(&self, w_param: usize) {
        let mut info = scroll_info(SIF_ALL);
        self.get_scroll_info(SB_VERT, &mut info);

        let top_line = self.base.top_line.get();
        let top_line_new = match i32::from(w_param as u16) {
            SB_LINEUP => top_line - 1,
            SB_LINEDOWN => top_line + 1,
            SB_PAGEUP => top_line - self.base.lines_to_scroll(),
            SB_PAGEDOWN => top_line + self.base.lines_to_scroll(),
            SB_TOP => 0,
            SB_BOTTOM => self.base.max_scroll_pos(),
            SB_THUMBPOSITION | SB_THUMBTRACK => info.nTrackPos as Line,
            _ => top_line,
        };
        self.base.scroll_to(top_line_new, true);
    }

    /// `HorizontalScrollMessage`: WM_HSCROLL.
    pub(super) fn horizontal_scroll_message(&self, w_param: usize) {
        const PIXELS_PER_ARROW: i32 = 20;
        let x_offset = self.base.model().x_offset;
        let page_width = trunc_i32(self.base.get_text_rectangle().width() * 2.0 / 3.0);
        let x_pos = match i32::from(w_param as u16) {
            SB_LINEUP => x_offset.wrapping_sub(PIXELS_PER_ARROW),
            // May move past the logical end
            SB_LINEDOWN => x_offset.wrapping_add(PIXELS_PER_ARROW),
            SB_PAGEUP => x_offset.wrapping_sub(page_width),
            SB_PAGEDOWN => x_offset.wrapping_add(page_width),
            SB_TOP => 0,
            SB_BOTTOM => self.base.scroll_width.get(),
            SB_THUMBPOSITION | SB_THUMBTRACK => {
                // Do NOT use wParam, its 16 bit and not enough for very long lines.
                let mut info = scroll_info(SIF_TRACKPOS);
                if self.get_scroll_info(SB_HORZ, &mut info) { info.nTrackPos } else { x_offset }
            }
            _ => x_offset,
        };
        self.horizontal_scroll_to_clamped(x_pos);
    }
}
