// Call tip layout for Scintilla's native popup.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_char, c_int, c_void};
use std::slice;

#[repr(C)]
struct Layout {
    highlight_start: usize,
    highlight_end: usize,
    inset: c_int,
    arrow_width: c_int,
    tab_width: c_int,
    line_height: c_int,
    ascent: f64,
    leading: f64,
    descent: f64,
}

#[repr(C)]
struct Segment {
    start_x: c_int,
    end_x: c_int,
    baseline: c_int,
    top: c_int,
    bottom: f64,
}

#[repr(C)]
struct Paint {
    measure: unsafe extern "C" fn(*mut c_void, *const c_char, usize, *mut f64) -> bool,
    text: unsafe extern "C" fn(*mut c_void, &Segment, *const c_char, usize, bool) -> bool,
    arrow: unsafe extern "C" fn(*mut c_void, &Segment, bool, bool) -> bool,
}

impl Layout {
    fn special(&self, byte: u8) -> bool {
        byte <= 2 || (self.tab_width > 0 && byte == b'\t')
    }

    fn next_tab(&self, x: c_int) -> c_int {
        let width = self.tab_width;
        ((x - self.inset + width) / width) * width + self.inset
    }
}

struct Painter<'a> {
    layout: &'a Layout,
    context: *mut c_void,
    paint: &'a Paint,
    draw: bool,
}

impl Painter<'_> {
    unsafe fn chunk(&self, mut text: &[u8], segment: &mut Segment, highlight: bool) -> Option<()> {
        while let Some(&first) = text.first() {
            let length = if self.layout.special(first) {
                1
            } else {
                text.iter()
                    .position(|&byte| self.layout.special(byte))
                    .unwrap_or(text.len())
            };
            let start = segment.start_x;
            match first {
                0..=2 => {
                    segment.end_x = start + self.layout.arrow_width;
                    if !unsafe { (self.paint.arrow)(self.context, segment, first == 1, self.draw) }
                    {
                        return None;
                    }
                }
                b'\t' if self.layout.tab_width > 0 => {
                    segment.end_x = self.layout.next_tab(start);
                }
                _ => {
                    let bytes = text.as_ptr().cast();
                    let mut width = 0.0;
                    if !unsafe { (self.paint.measure)(self.context, bytes, length, &mut width) } {
                        return None;
                    }
                    segment.end_x = start + width.round() as c_int;
                    if self.draw
                        && !unsafe {
                            (self.paint.text)(self.context, segment, bytes, length, highlight)
                        }
                    {
                        return None;
                    }
                }
            }
            segment.start_x = segment.end_x;
            text = &text[length..];
        }
        Some(())
    }

    unsafe fn lines(&self, mut text: &[u8]) -> Option<c_int> {
        let ascent = (self.layout.ascent - self.layout.leading).round() as c_int;
        let mut segment = Segment {
            start_x: self.layout.inset,
            end_x: self.layout.inset,
            baseline: ascent + 2,
            top: 1,
            bottom: f64::from(ascent + 2) + self.layout.descent + 1.0,
        };
        let mut max_width = 0;
        let mut line_start = 0;
        while !text.is_empty() {
            let newline = text.iter().position(|&byte| byte == b'\n');
            let line = &text[..newline.unwrap_or(text.len())];
            let line_end = line_start + line.len();
            let start = self.layout.highlight_start.clamp(line_start, line_end) - line_start;
            let end = self.layout.highlight_end.clamp(line_start, line_end) - line_start;
            segment.start_x = self.layout.inset;
            unsafe {
                self.chunk(&line[..start], &mut segment, false)?;
                self.chunk(&line[start..end], &mut segment, true)?;
                self.chunk(&line[end..], &mut segment, false)?;
            }
            max_width = max_width.max(segment.start_x);
            let Some(newline) = newline else {
                break;
            };
            text = &text[newline + 1..];
            line_start = line_end + 1;
            segment.baseline += self.layout.line_height;
            segment.top += self.layout.line_height;
            segment.bottom += f64::from(self.layout.line_height);
        }
        Some(max_width)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_call_tip_layout(
    text: *const c_char,
    len: usize,
    layout: &Layout,
    context: *mut c_void,
    paint: &Paint,
    draw: bool,
) -> c_int {
    let text = unsafe { slice::from_raw_parts(text.cast(), len) };
    let painter = Painter {
        layout,
        context,
        paint,
        draw,
    };
    unsafe { painter.lines(text) }.unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_call_tip_height(
    text: *const c_char,
    len: usize,
    line_height: c_int,
    leading: c_int,
    border: c_int,
) -> c_int {
    let text = unsafe { slice::from_raw_parts(text.cast::<u8>(), len) };
    let lines = 1 + text.iter().filter(|&&byte| byte == b'\n').count() as c_int;
    line_height * lines - leading + border * 2
}
