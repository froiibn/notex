//! EDIFACT styling based on the vendored Lexilla lexer by Iain Clarke,
//! IMCSoft and Inobiz AB. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const SEGMENT_START: i32 = 1;
const SEGMENT_END: i32 = 2;
const ELEMENT: i32 = 3;
const COMPOSITE: i32 = 4;
const UNA: i32 = 6;
const UNH: i32 = 7;
const BAD_SEGMENT: i32 = 8;
const FOLD_BASE: i32 = 0x0400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Separators {
    component: u8,
    element: u8,
    release: u8,
    segment: u8,
}

impl Default for Separators {
    fn default() -> Self {
        Self {
            component: b':',
            element: b'+',
            release: b'?',
            segment: b'\'',
        }
    }
}

unsafe extern "C-unwind" {
    fn notex_edifact_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_edifact_start(accessor: *mut c_void, position: isize);
    fn notex_edifact_paint(accessor: *mut c_void, position: isize, style: i32);
    fn notex_edifact_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_edifact_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_edifact_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\r' | b'\n' | b' ')
}

struct Accessor {
    handle: *mut c_void,
    length: isize,
}

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_edifact_byte(self.handle, position) }
    }

    fn line(&self, position: isize) -> isize {
        unsafe { notex_edifact_line(self.handle, position) }
    }

    fn paint(&self, position: isize, style: i32) {
        unsafe { notex_edifact_paint(self.handle, position, style) };
    }

    fn header(&self, position: isize) -> Option<[u8; 3]> {
        (self.length - position >= 3).then(|| {
            [
                self.byte(position),
                self.byte(position + 1),
                self.byte(position + 2),
            ]
        })
    }

    fn previous_end(&self, position: isize, segment: u8) -> isize {
        (1..=position.min(self.length - 1))
            .rev()
            .find(|&position| self.byte(position) == segment)
            .unwrap_or(0)
    }

    fn skip_space(&self, start: isize, end: isize) -> isize {
        (start..end)
            .find(|&position| !space(self.byte(position)))
            .unwrap_or(end)
    }

    fn separators(&self, finish: isize) -> Separators {
        let limit = if finish < 9 { self.length } else { finish - 9 };
        let start = self.skip_space(0, limit);
        if start < limit && self.length - start >= 9 && self.header(start) == Some(*b"UNA") {
            Separators {
                component: self.byte(start + 3),
                element: self.byte(start + 4),
                release: self.byte(start + 6),
                segment: self.byte(start + 8),
            }
        } else {
            Separators::default()
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_edifact_lex(
    handle: *mut c_void,
    separators: &mut Separators,
    start: isize,
    finish: isize,
    length: isize,
    highlight_all_un: bool,
) {
    let accessor = Accessor { handle, length };
    *separators = accessor.separators(finish);
    let previous = accessor.previous_end(start, separators.segment);
    let mut position = if previous == 0 { 0 } else { previous + 1 };
    unsafe { notex_edifact_start(handle, position) };

    while position < finish {
        position = accessor.skip_space(position, finish);
        if position > 0 {
            accessor.paint(position - 1, DEFAULT);
        }
        if position >= finish {
            break;
        }
        let Some(header) = accessor.header(position) else {
            accessor.paint(finish - 1, BAD_SEGMENT);
            break;
        };
        if !header.iter().all(u8::is_ascii_uppercase) {
            break;
        }
        if &header == b"UNA" {
            if length - position < 9 {
                accessor.paint(finish - 1, BAD_SEGMENT);
                break;
            }
            position += 9;
            accessor.paint(position - 1, UNA);
            continue;
        }
        let segment_start = position;
        position += 3;
        let highlighted =
            matches!(&header, b"UNH" | b"UNG") || highlight_all_un && header.starts_with(b"UN");
        accessor.paint(position - 1, if highlighted { UNH } else { SEGMENT_START });

        let mut terminated = false;
        while position < finish {
            let byte = accessor.byte(position);
            if byte == separators.release {
                position = position.saturating_add(2);
                continue;
            }
            if byte == separators.segment {
                let style = if accessor.line(segment_start) == accessor.line(position) {
                    SEGMENT_END
                } else {
                    BAD_SEGMENT
                };
                accessor.paint(position, style);
                position += 1;
                terminated = true;
                break;
            }
            let style = if byte == separators.component {
                COMPOSITE
            } else if byte == separators.element {
                ELEMENT
            } else {
                DEFAULT
            };
            accessor.paint(position, style);
            position += 1;
        }
        if !terminated {
            unsafe { notex_edifact_start(handle, segment_start) };
            accessor.paint(finish - 1, BAD_SEGMENT);
            break;
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_edifact_fold(
    handle: *mut c_void,
    separators: &Separators,
    start: isize,
    finish: isize,
    length: isize,
) {
    let accessor = Accessor { handle, length };
    let mut position = accessor.previous_end(start, separators.segment);
    let line = accessor.line(position);
    let mut level = if line > 0 {
        unsafe { notex_edifact_level(handle, line - 1) }
    } else {
        FOLD_BASE
    };
    let mut indent = level & FOLD_MASK;
    let mut next_indent = indent;
    let mut awaiting_segment = true;

    while position < finish {
        let byte = accessor.byte(position);
        match byte {
            b'\t' | b'\r' | b' ' => {}
            b'\n' => {
                unsafe { notex_edifact_set_level(handle, accessor.line(position), level | indent) };
                level = FOLD_BASE;
                indent = next_indent;
            }
            byte if byte == separators.release => {
                position = position.saturating_add(2);
                continue;
            }
            byte if byte == separators.segment => awaiting_segment = true,
            _ if awaiting_segment => {
                if let Some([b'U', b'N', kind]) = accessor.header(position) {
                    awaiting_segment = false;
                    match kind {
                        b'H' | b'G' => {
                            next_indent += 1;
                            level = FOLD_BASE | FOLD_HEADER;
                        }
                        b'T' | b'E' if next_indent > 0 => next_indent -= 1,
                        _ => {}
                    }
                    position += 3;
                    continue;
                }
            }
            _ => {}
        }
        position += 1;
    }
}
