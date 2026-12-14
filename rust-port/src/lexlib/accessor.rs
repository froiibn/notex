//! Buffered document access for lexers: Lexilla's `LexAccessor` and `Accessor`
//! (lexlib/LexAccessor.h, LexAccessor.cxx, Accessor.cxx) and `PropSetSimple`.
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::document::{Document, IDocument, Position};
use std::{collections::BTreeMap, ffi::c_char};

const BUFFER_SIZE: usize = 4000;
const SLOP_SIZE: Position = (BUFFER_SIZE / 8) as Position;
const EXTREME_POSITION: Position = 0x7FFF_FFFF;

pub const SC_FOLDLEVELBASE: i32 = 0x400;
pub const SC_FOLDLEVELWHITEFLAG: i32 = 0x1000;
pub const SC_FOLDLEVELHEADERFLAG: i32 = 0x2000;

pub const WS_SPACE: i32 = 1;
pub const WS_TAB: i32 = 2;
pub const WS_SPACE_TAB: i32 = 4;
pub const WS_INCONSISTENT: i32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    EightBit,
    Unicode,
    Dbcs,
}

/// Lexilla's `PFNIsCommentLeader`.
pub type CommentLeader<'a> = &'a mut dyn FnMut(&mut Accessor, Position, Position) -> bool;

/// Lexilla's `MakeLowerCase`: ASCII letters only.
#[inline]
pub fn make_lower_case(ch: u8) -> u8 {
    if ch.is_ascii_uppercase() { ch - b'A' + b'a' } else { ch }
}

/// `atoi`: leading white space, an optional sign and decimal digits. A value beyond the
/// range of `int` stays at the limit, as in the Universal C runtime; `msvcrt.dll`, which a
/// GNU build can link, wraps it around.
pub fn c_atoi(text: &[u8]) -> i32 {
    let byte_at = |index: usize| text.get(index).copied().unwrap_or_default();
    let mut i = 0;
    while matches!(byte_at(i), b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r') {
        i += 1;
    }
    let negative = byte_at(i) == b'-';
    if matches!(byte_at(i), b'+' | b'-') {
        i += 1;
    }
    let mut value: i64 = 0;
    while byte_at(i).is_ascii_digit() {
        value = (value * 10 + i64::from(byte_at(i) - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Lexilla's `PropSetSimple`: string properties with an integer reader.
#[derive(Default)]
pub struct PropSet {
    values: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl PropSet {
    /// Stores the value; returns whether anything changed.
    pub fn set(&mut self, key: &[u8], value: &[u8]) -> bool {
        match self.values.get_mut(key) {
            Some(previous) if &previous[..previous.len() - 1] == value => false,
            Some(previous) => {
                previous.clear();
                previous.extend_from_slice(value);
                previous.push(0);
                true
            }
            None => {
                let mut terminated = value.to_vec();
                terminated.push(0);
                self.values.insert(key.to_vec(), terminated);
                true
            }
        }
    }
    /// The value with its terminator, or an empty string.
    pub fn get_terminated(&self, key: &[u8]) -> *const c_char {
        self.values
            .get(key)
            .map_or(c"".as_ptr(), |value| value.as_ptr().cast())
    }
    pub fn get(&self, key: &[u8]) -> &[u8] {
        self.values
            .get(key)
            .map_or(&[], |value| &value[..value.len() - 1])
    }
    pub fn get_int(&self, key: &[u8], default_value: i32) -> i32 {
        let value = self.get(key);
        // Like `GetInt`, which reads the stored C string: empty up to its first NUL.
        if value.first().is_none_or(|&byte| byte == 0) { default_value } else { c_atoi(value) }
    }
}

pub struct Accessor {
    access: Document,
    buf: [u8; BUFFER_SIZE + 1],
    start_pos: Position,
    end_pos: Position,
    code_page: i32,
    encoding: Encoding,
    len_doc: Position,
    style_buf: [u8; BUFFER_SIZE],
    valid_len: Position,
    start_seg: usize,
    start_pos_styling: Position,
    #[allow(dead_code)]
    document_version: i32,
    props: *const PropSet,
}

impl Accessor {
    /// # Safety
    /// `access` must stay valid while the accessor is used, and `props`
    /// must be null or outlive it.
    pub unsafe fn new(access: *mut IDocument, props: *const PropSet) -> Self {
        let access = Document(access);
        let code_page = access.code_page();
        let len_doc = access.length();
        let document_version = access.version();
        let encoding = match code_page {
            65001 => Encoding::Unicode,
            932 | 936 | 949 | 950 | 1361 => Encoding::Dbcs,
            _ => Encoding::EightBit,
        };
        Self {
            access,
            buf: [0; BUFFER_SIZE + 1],
            start_pos: EXTREME_POSITION,
            end_pos: 0,
            code_page,
            encoding,
            len_doc,
            style_buf: [0; BUFFER_SIZE],
            valid_len: 0,
            start_seg: 0,
            start_pos_styling: 0,
            document_version,
            props,
        }
    }

    fn fill(&mut self, position: Position) {
        self.start_pos = position - SLOP_SIZE;
        if self.start_pos + BUFFER_SIZE as Position > self.len_doc {
            self.start_pos = self.len_doc - BUFFER_SIZE as Position;
        }
        if self.start_pos < 0 {
            self.start_pos = 0;
        }
        self.end_pos = self.start_pos + BUFFER_SIZE as Position;
        if self.end_pos > self.len_doc {
            self.end_pos = self.len_doc;
        }
        let count = self.end_pos - self.start_pos;
        unsafe {
            self.access
                .get_char_range(self.buf.as_mut_ptr(), self.start_pos, count);
        }
        self.buf[count as usize] = 0;
    }

    /// `operator[]`. The native accessor reads its buffer without a bounds
    /// check; positions the buffer cannot hold read as NUL here.
    pub fn at(&mut self, position: Position) -> u8 {
        if position < self.start_pos || position >= self.end_pos {
            self.fill(position);
        }
        let index = position.wrapping_sub(self.start_pos);
        if (0..=BUFFER_SIZE as Position).contains(&index) {
            self.buf[index as usize]
        } else {
            0
        }
    }

    pub fn multi_byte_access(&self) -> Document {
        self.access
    }
    pub fn document(&self) -> *mut IDocument {
        self.access.0
    }

    pub fn safe_get_char_at(&mut self, position: Position, default: u8) -> u8 {
        if position < self.start_pos || position >= self.end_pos {
            self.fill(position);
            if position < self.start_pos || position >= self.end_pos {
                return default;
            }
        }
        self.buf[(position - self.start_pos) as usize]
    }

    pub fn is_lead_byte(&self, ch: u8) -> bool {
        ch >= 0x80 && self.encoding == Encoding::Dbcs && self.access.is_dbcs_lead_byte(ch)
    }
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }
    pub fn code_page(&self) -> i32 {
        self.code_page
    }

    /// `Match(pos, const char *)`.
    pub fn matches(&mut self, position: Position, text: &[u8]) -> bool {
        text.iter()
            .enumerate()
            .all(|(index, &byte)| byte == self.safe_get_char_at(position + index as Position, b' '))
    }
    pub fn match_ignore_case(&mut self, position: Position, text: &[u8]) -> bool {
        text.iter().enumerate().all(|(index, &byte)| {
            byte == make_lower_case(self.safe_get_char_at(position + index as Position, b' '))
        })
    }

    /// Copies the first `len - 1` bytes of `[start, end)` and terminates them.
    ///
    /// # Safety
    /// `s` must have room for `len` bytes and `len` must not be zero.
    pub unsafe fn get_range_into(&self, start: usize, end: usize, s: *mut u8, len: usize) {
        unsafe { std::ptr::write_bytes(s, 0, len) };
        let end = end.min(start.wrapping_add(len).wrapping_sub(1)).min(self.len_doc as usize);
        let count = end.saturating_sub(start);
        if start >= self.start_pos as usize && end <= self.end_pos as usize {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    self.buf.as_ptr().add(start - self.start_pos as usize),
                    s,
                    count,
                );
            }
        } else {
            unsafe {
                self.access
                    .get_char_range(s, start as Position, count as Position)
            };
        }
    }
    /// # Safety
    /// As [`Self::get_range_into`].
    pub unsafe fn get_range_lowered_into(&self, start: usize, end: usize, s: *mut u8, len: usize) {
        unsafe { self.get_range_into(start, end, s, len) };
        let mut cursor = s;
        unsafe {
            while *cursor != 0 {
                *cursor = make_lower_case(*cursor);
                cursor = cursor.add(1);
            }
        }
    }
    /// All bytes of `[start, end)`; the native version stops at an embedded NUL
    /// only when lowering.
    pub fn get_range(&self, start: usize, end: usize) -> Vec<u8> {
        let end = end.min(self.len_doc as usize);
        let count = end.saturating_sub(start);
        let mut text = vec![0u8; count + 1];
        unsafe { self.get_range_into(start, end, text.as_mut_ptr(), count + 1) };
        text.truncate(count);
        text
    }
    pub fn get_range_lowered(&self, start: usize, end: usize) -> Vec<u8> {
        let end = end.min(self.len_doc as usize);
        let count = end.saturating_sub(start);
        let mut text = vec![0u8; count + 1];
        unsafe { self.get_range_lowered_into(start, end, text.as_mut_ptr(), count + 1) };
        text.truncate(count);
        text
    }

    pub fn style_at(&self, position: Position) -> u8 {
        self.access.style_at(position) as u8
    }
    pub fn style_index_at(&self, position: Position) -> i32 {
        i32::from(self.style_at(position))
    }
    pub fn buffer_style_at(&self, position: Position) -> i32 {
        let index = position - self.start_pos_styling;
        if index >= 0 && index < self.valid_len {
            return i32::from(self.style_buf[index as usize]);
        }
        i32::from(self.access.style_at(position) as u8)
    }
    pub fn get_line(&self, position: Position) -> Position {
        self.access.line_from_position(position)
    }
    pub fn line_start(&self, line: Position) -> Position {
        self.access.line_start(line)
    }
    pub fn line_end(&self, line: Position) -> Position {
        self.access.line_end(line)
    }
    pub fn level_at(&self, line: Position) -> i32 {
        self.access.get_level(line)
    }
    pub fn length(&self) -> Position {
        self.len_doc
    }
    pub fn flush(&mut self) {
        if self.valid_len > 0 {
            unsafe {
                self.access
                    .set_styles(self.valid_len, self.style_buf.as_ptr())
            };
            self.start_pos_styling += self.valid_len;
            self.valid_len = 0;
        }
    }
    pub fn get_line_state(&self, line: Position) -> i32 {
        self.access.get_line_state(line)
    }
    pub fn set_line_state(&mut self, line: Position, state: i32) -> i32 {
        self.access.set_line_state(line, state)
    }
    pub fn start_at(&mut self, start: usize) {
        self.access.start_styling(start as Position);
        self.start_pos_styling = start as Position;
    }
    pub fn get_start_segment(&self) -> usize {
        self.start_seg
    }
    pub fn start_segment(&mut self, position: usize) {
        self.start_seg = position;
    }
    /// Styles `[start segment, pos + 1)`; `pos` may be `usize::MAX` for -1.
    pub fn colour_to(&mut self, pos: usize, style: i32) {
        let pos = pos.wrapping_add(1);
        if pos > self.start_seg {
            let len = pos - self.start_seg;
            if (self.valid_len as usize).wrapping_add(len) >= BUFFER_SIZE {
                self.flush();
            }
            let attr = (style & 0xff) as u8;
            self.start_seg += len;
            if (self.valid_len as usize).wrapping_add(len) < BUFFER_SIZE {
                for _ in 0..len {
                    self.style_buf[self.valid_len as usize] = attr;
                    self.valid_len += 1;
                }
            } else {
                self.access.set_style_for(len as Position, attr);
            }
        }
    }
    pub fn set_level(&mut self, line: Position, level: i32) {
        self.access.set_level(line, level);
    }
    pub fn set_level_if_different(&mut self, line: Position, level: i32) {
        if level != self.access.get_level(line) {
            self.access.set_level(line, level);
        }
    }
    pub fn indicator_fill(&mut self, start: Position, end: Position, indicator: i32, value: i32) {
        self.access.decoration_set_current_indicator(indicator);
        self.access.decoration_fill_range(start, value, end - start);
    }
    pub fn change_lexer_state(&mut self, start: Position, end: Position) {
        self.access.change_lexer_state(start, end);
    }

    // Accessor
    pub fn props(&self) -> Option<&PropSet> {
        unsafe { self.props.as_ref() }
    }
    pub fn get_property_int(&self, key: &[u8], default_value: i32) -> i32 {
        self.props()
            .map_or(default_value, |props| props.get_int(key, default_value))
    }
    /// `Accessor::IndentAmount`.
    pub fn indent_amount(
        &mut self,
        line: Position,
        flags: Option<&mut i32>,
        is_comment_leader: Option<CommentLeader>,
    ) -> i32 {
        let end = self.length();
        let mut space_flags = 0;
        let mut pos = self.line_start(line);
        let mut ch = self.at(pos);
        let mut indent = 0;
        let mut in_prev_prefix = line > 0;
        let mut pos_prev = if in_prev_prefix { self.line_start(line - 1) } else { 0 };
        while (ch == b' ' || ch == b'\t') && pos < end {
            if in_prev_prefix {
                let ch_prev = self.at(pos_prev);
                pos_prev += 1;
                if ch_prev == b' ' || ch_prev == b'\t' {
                    if ch_prev != ch {
                        space_flags |= WS_INCONSISTENT;
                    }
                } else {
                    in_prev_prefix = false;
                }
            }
            if ch == b' ' {
                space_flags |= WS_SPACE;
                indent += 1;
            } else {
                space_flags |= WS_TAB;
                if space_flags & WS_SPACE != 0 {
                    space_flags |= WS_SPACE_TAB;
                }
                indent = (indent / 8 + 1) * 8;
            }
            pos += 1;
            ch = self.at(pos);
        }
        if let Some(flags) = flags {
            *flags = space_flags;
        }
        indent += SC_FOLDLEVELBASE;
        let white = self.line_start(line) == self.length()
            || matches!(ch, b' ' | b'\t' | b'\n' | b'\r')
            || is_comment_leader.is_some_and(|leader| leader(self, pos, end - pos));
        if white { indent | SC_FOLDLEVELWHITEFLAG } else { indent }
    }
}

/// Lexilla's `FoldLevelFlags`.
pub fn fold_level_flags(level_line: i32, level_next: i32, white: bool, header_permitted: bool) -> i32 {
    let mut flags = 0;
    if white {
        flags |= SC_FOLDLEVELWHITEFLAG;
    }
    if level_line < level_next && header_permitted {
        flags |= SC_FOLDLEVELHEADERFLAG;
    }
    flags
}
