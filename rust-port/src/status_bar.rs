use std::cell::{Cell, RefCell};
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    DEFAULT_GUI_FONT, GetDC, GetStockObject, GetTextExtentPoint32W, HFONT, ReleaseDC, SelectObject,
};
use windows_sys::Win32::UI::Controls::{
    CCS_NOPARENTALIGN, CCS_NORESIZE, SB_GETBORDERS, SB_SETPARTS, SB_SETTEXTW, SBARS_TOOLTIPS, STATUSCLASSNAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, SendMessageW, WM_GETFONT, WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};

pub const DOCUMENT_TYPE: usize = 0;
pub const DOCUMENT_SIZE: usize = 1;
pub const CARET_POSITION: usize = 2;
/// Word wrap on or off, which a click toggles. After the original's six parts, so
/// those keep their indexes.
pub const WORD_WRAP: usize = 6;
pub const PARTS: usize = 7;
/// The parts that act on one click; only they show a hover background, like a button.
/// The document type, its size and the caret position take a double click, which a
/// button-like background would misstate.
pub const CLICKABLE: [usize; 1] = [WORD_WRAP];
/// Space on each side of a part's text, at 96 DPI. Two of them separate two parts.
pub const PADDING: i32 = 10;
/// Separates the notes that follow the document size in its part. A note that starts
/// with `WARNING` is a warning: it is drawn with a warning sign and color.
pub const NOTE: char = '\t';
pub const WARNING: char = '!';

/// The status bar has two groups: the document type and size on the left, the caret,
/// line ending, encoding, typing mode and word wrap on the right. Each part is as wide
/// as its text; the size part takes the space between the groups.
pub struct StatusBar {
    hwnd: HWND,
    width: Cell<i32>,
    edges: Cell<[i32; PARTS]>,
    baseline: RefCell<[String; PARTS]>,
}

impl StatusBar {
    pub fn create(owner: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                STATUSCLASSNAMEW,
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_CLIPSIBLINGS
                    | SBARS_TOOLTIPS
                    | CCS_NOPARENTALIGN as u32
                    | CCS_NORESIZE as u32,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let bar = Self {
            hwnd,
            width: Cell::new(0),
            edges: Cell::new([0; PARTS]),
            baseline: Default::default(),
        };
        bar.layout();
        Ok(bar)
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Lays the parts out for a bar `width` wide. Called on every layout of the main
    /// window, also after a font or DPI change, so it measures the texts again.
    pub fn size_parts(&self, width: i32) {
        self.width.set(width);
        self.layout();
    }

    pub fn update(&mut self, values: [String; PARTS]) {
        let mut changed = false;
        for (index, value) in values.into_iter().enumerate() {
            if self.baseline.borrow()[index] != value {
                let text: Vec<_> = value.encode_utf16().chain([0]).collect();
                self.send_text(index, &text);
                self.baseline.borrow_mut()[index] = value;
                changed = true;
            }
        }
        if changed {
            self.layout();
        }
    }

    /// Shows `text` in a part until the next update changes it, as macros and plugins do.
    pub fn set_text(&self, index: usize, text: &[u16]) -> bool {
        if index >= PARTS || text.last() != Some(&0) || !self.send_text(index, text) {
            return false;
        }
        self.baseline.borrow_mut()[index] = String::from_utf16_lossy(&text[..text.len() - 1]);
        self.layout();
        true
    }

    fn send_text(&self, index: usize, text: &[u16]) -> bool {
        unsafe { SendMessageW(self.hwnd, SB_SETTEXTW, index, text.as_ptr() as isize) != 0 }
    }

    fn layout(&self) {
        let padding = crate::dpi::scale(PADDING, crate::dpi::window_dpi(self.hwnd));
        // The control leaves a gap between parts that their rectangles lose.
        let mut borders = [0i32; 3];
        unsafe { SendMessageW(self.hwnd, SB_GETBORDERS, 0, borders.as_mut_ptr() as isize) };
        let gap = borders[2].max(0);
        let widths = {
            let texts = self.baseline.borrow();
            let measured = measure(self.hwnd, &texts);
            std::array::from_fn(|index| measured[index] + 2 * padding + gap)
        };
        let edges = edges(self.width.get(), widths, padding);
        if self.edges.replace(edges) != edges {
            unsafe { SendMessageW(self.hwnd, SB_SETPARTS, PARTS, edges.as_ptr() as isize) };
        }
    }
}

/// The text widths of the parts in the status bar's font. The notes of the size part
/// are left out: that part takes the free space anyway.
fn measure(window: HWND, texts: &[String; PARTS]) -> [i32; PARTS] {
    let dc = unsafe { GetDC(window) };
    if dc.is_null() {
        return [0; PARTS];
    }
    // The font the status bar paints with, as `dark_mode` selects it.
    let mut font = unsafe { SendMessageW(window, WM_GETFONT, 0, 0) } as HFONT;
    if font.is_null() {
        font = unsafe { GetStockObject(DEFAULT_GUI_FONT) } as HFONT;
    }
    let previous = unsafe { SelectObject(dc, font) };
    let widths = std::array::from_fn(|index| {
        let text = &texts[index];
        let text = if index == DOCUMENT_SIZE { text.split(NOTE).next().unwrap_or("") } else { text };
        text_width(dc, text)
    });
    unsafe { SelectObject(dc, previous) };
    unsafe { ReleaseDC(window, dc) };
    widths
}

pub fn text_width(dc: windows_sys::Win32::Graphics::Gdi::HDC, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe { GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size) };
    size.cx
}

/// The right edges of the parts for a bar `width` wide, from the parts' widths. The
/// right group ends `margin` from the right; the size part takes the space between the
/// groups and is the first to shrink when the bar is narrow.
pub fn edges(width: i32, widths: [i32; PARTS], margin: i32) -> [i32; PARTS] {
    let first = widths[DOCUMENT_TYPE].min(width.max(0));
    let right: i32 = widths[CARET_POSITION..].iter().sum::<i32>() + margin;
    let mut edges = [0; PARTS];
    edges[DOCUMENT_TYPE] = first;
    edges[DOCUMENT_SIZE] = (width - right).max(first);
    for index in CARET_POSITION..PARTS {
        edges[index] = edges[index - 1] + widths[index];
    }
    // The last part reaches the right end, margin included.
    edges[PARTS - 1] = -1;
    edges
}

/// `1234567` as `1,234,567`.
pub fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(56789), "56,789");
        assert_eq!(grouped(1234567), "1,234,567");
    }

    #[test]
    fn parts_fit_their_text_and_the_size_part_takes_the_rest() {
        let widths = [80, 120, 90, 30, 50, 30, 70];
        let edges = edges(1000, widths, 10);
        assert_eq!(edges[DOCUMENT_TYPE], 80);
        // The right group: 90 + 30 + 50 + 30 + 70 + 10 = 280 from the right.
        assert_eq!(edges[DOCUMENT_SIZE], 720);
        assert_eq!(&edges[CARET_POSITION..], &[810, 840, 890, 920, -1]);
        // Narrow: the size part shrinks to nothing, the type part keeps its width.
        let narrow = super::edges(300, widths, 10);
        assert_eq!(narrow[DOCUMENT_SIZE], 80);
        assert_eq!(narrow[CARET_POSITION], 170);
    }
}
