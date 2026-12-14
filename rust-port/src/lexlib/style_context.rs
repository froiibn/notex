//! Lexilla's `StyleContext` (lexlib/StyleContext.h, StyleContext.cxx).
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::{
    accessor::{Accessor, Encoding, make_lower_case},
    document::{Document, Position},
};

pub struct StyleContext {
    styler: *mut Accessor,
    multi_byte_access: Option<Document>,
    length_document: usize,
    end_pos: usize,
    line_doc_end: Position,
    pos_relative: usize,
    current_pos_last_relative: usize,
    offset_relative: Position,

    pub current_pos: usize,
    pub current_line: Position,
    pub line_end: Position,
    pub line_start_next: Position,
    pub at_line_start: bool,
    pub at_line_end: bool,
    pub state: i32,
    pub ch_prev: i32,
    pub ch: i32,
    pub width: Position,
    pub ch_next: i32,
    pub width_next: Position,
}

impl StyleContext {
    /// # Safety
    /// `styler` must outlive the context and not move while it is used.
    pub unsafe fn new(start: usize, length: usize, init_style: i32, styler: *mut Accessor) -> Self {
        unsafe { Self::with_mask(start, length, init_style, styler, 0xff) }
    }

    /// # Safety
    /// As [`Self::new`].
    pub unsafe fn with_mask(
        start: usize,
        length: usize,
        init_style: i32,
        styler: *mut Accessor,
        mask: u8,
    ) -> Self {
        let s = unsafe { &mut *styler };
        let multi_byte_access =
            (s.encoding() != Encoding::EightBit).then(|| s.multi_byte_access());
        let length_document = s.length() as usize;
        let end_pos = if start.wrapping_add(length) < length_document {
            start.wrapping_add(length)
        } else {
            length_document + 1
        };
        let line_doc_end = s.get_line(length_document as Position);
        let current_line = s.get_line(start as Position);
        let line_end = s.line_end(current_line);
        let line_start_next = s.line_start(current_line + 1);
        let at_line_start = s.line_start(current_line) as usize == start;
        // The mask is a `char`; the native expression sign-extends it.
        let state = init_style & i32::from(mask as i8);
        let mut context = Self {
            styler,
            multi_byte_access,
            length_document,
            end_pos,
            line_doc_end,
            pos_relative: 0,
            current_pos_last_relative: usize::MAX,
            offset_relative: 0,
            current_pos: start,
            current_line,
            line_end,
            line_start_next,
            at_line_start,
            at_line_end: false,
            state,
            ch_prev: 0,
            ch: 0,
            width: 0,
            ch_next: 0,
            width_next: 1,
        };
        s.start_at(start);
        s.start_segment(start);
        context.ch_prev = context.get_relative_character(-1);
        context.get_next_char();
        context.ch = context.ch_next;
        context.width = context.width_next;
        context.get_next_char();
        context
    }

    #[inline]
    pub fn styler(&mut self) -> &mut Accessor {
        unsafe { &mut *self.styler }
    }
    pub fn styler_ptr(&self) -> *mut Accessor {
        self.styler
    }

    fn get_next_char(&mut self) {
        let position = (self.current_pos as Position).wrapping_add(self.width);
        if let Some(document) = self.multi_byte_access {
            self.ch_next = document.get_character_and_width(position, &mut self.width_next);
        } else {
            self.ch_next = i32::from(self.styler().safe_get_char_at(position, 0));
        }
        let current = self.current_pos as Position;
        self.at_line_end = if self.current_line < self.line_doc_end {
            current >= self.line_start_next - 1
        } else {
            current >= self.line_start_next
        };
    }

    fn colour_current(&mut self) {
        let back = if self.current_pos > self.length_document { 2 } else { 1 };
        let position = self.current_pos.wrapping_sub(back);
        let state = self.state;
        self.styler().colour_to(position, state);
    }

    pub fn complete(&mut self) {
        self.colour_current();
        self.styler().flush();
    }
    pub fn more(&self) -> bool {
        self.current_pos < self.end_pos
    }
    pub fn forward(&mut self) {
        if self.current_pos < self.end_pos {
            self.at_line_start = self.at_line_end;
            if self.at_line_start {
                self.current_line += 1;
                let line = self.current_line;
                self.line_end = self.styler().line_end(line);
                self.line_start_next = self.styler().line_start(line + 1);
            }
            self.ch_prev = self.ch;
            self.current_pos = self.current_pos.wrapping_add(self.width as usize);
            self.ch = self.ch_next;
            self.width = self.width_next;
            self.get_next_char();
        } else {
            self.at_line_start = false;
            self.ch_prev = i32::from(b' ');
            self.ch = i32::from(b' ');
            self.ch_next = i32::from(b' ');
            self.at_line_end = true;
        }
    }
    pub fn forward_by(&mut self, count: Position) {
        for _ in 0..count.max(0) {
            self.forward();
        }
    }
    pub fn forward_bytes(&mut self, count: Position) {
        let forward_pos = self.current_pos.wrapping_add(count as usize);
        while forward_pos > self.current_pos {
            let start = self.current_pos;
            self.forward();
            if self.current_pos == start {
                return;
            }
        }
    }
    pub fn change_state(&mut self, state: i32) {
        self.state = state;
    }
    pub fn set_state(&mut self, state: i32) {
        self.colour_current();
        self.state = state;
    }
    pub fn forward_set_state(&mut self, state: i32) {
        self.forward();
        self.colour_current();
        self.state = state;
    }
    pub fn length_current(&self) -> Position {
        let start = unsafe { (*self.styler).get_start_segment() };
        self.current_pos.wrapping_sub(start) as Position
    }
    pub fn get_relative_char(&mut self, n: Position, default: u8) -> u8 {
        let position = (self.current_pos as Position).wrapping_add(n);
        self.styler().safe_get_char_at(position, default)
    }
    pub fn get_relative(&mut self, n: Position) -> i32 {
        i32::from(self.get_relative_char(n, 0))
    }
    pub fn get_relative_character(&mut self, n: Position) -> i32 {
        if n == 0 {
            return self.ch;
        }
        if let Some(document) = self.multi_byte_access {
            if self.current_pos_last_relative != self.current_pos
                || (n > 0 && (self.offset_relative < 0 || n < self.offset_relative))
                || (n < 0 && (self.offset_relative > 0 || n > self.offset_relative))
            {
                self.pos_relative = self.current_pos;
                self.offset_relative = 0;
            }
            let diff = n - self.offset_relative;
            let position = document.get_relative_position(self.pos_relative as Position, diff);
            let result = document.get_character_and_width(position, std::ptr::null_mut());
            self.pos_relative = position as usize;
            self.current_pos_last_relative = self.current_pos;
            self.offset_relative = n;
            result
        } else {
            self.get_relative(n)
        }
    }
    pub fn match_line_end(&self) -> bool {
        self.current_pos as Position == self.line_end
    }
    pub fn match1(&self, ch0: u8) -> bool {
        self.ch == i32::from(ch0)
    }
    pub fn match2(&self, ch0: u8, ch1: u8) -> bool {
        self.ch == i32::from(ch0) && self.ch_next == i32::from(ch1)
    }
    /// `Match(const char *)`; `text` excludes the terminator.
    pub fn match_str(&mut self, text: &[u8]) -> bool {
        let Some((&first, rest)) = text.split_first() else {
            // The native loop compares the terminator against `ch`.
            return self.ch == 0;
        };
        if self.ch != i32::from(first) {
            return false;
        }
        let Some((&second, rest)) = rest.split_first() else {
            return true;
        };
        if self.ch_next != i32::from(second) {
            return false;
        }
        for (index, &byte) in rest.iter().enumerate() {
            if byte != self.get_relative_char(2 + index as Position, 0) {
                return false;
            }
        }
        true
    }
    pub fn match_ignore_case(&mut self, text: &[u8]) -> bool {
        let lower = |ch: i32| if (0..256).contains(&ch) { i32::from(make_lower_case(ch as u8)) } else { ch };
        let Some((&first, rest)) = text.split_first() else {
            return lower(self.ch) == 0;
        };
        if lower(self.ch) != i32::from(first) {
            return false;
        }
        let Some((&second, rest)) = rest.split_first() else {
            return true;
        };
        if lower(self.ch_next) != i32::from(second) {
            return false;
        }
        for (index, &byte) in rest.iter().enumerate() {
            if byte != make_lower_case(self.get_relative_char(2 + index as Position, 0)) {
                return false;
            }
        }
        true
    }
    pub fn match_ignore_case2(&mut self, text: &[u8]) -> bool {
        let lower = |ch: i32| if (0..256).contains(&ch) { i32::from(make_lower_case(ch as u8)) } else { ch };
        let Some((&first, rest)) = text.split_first() else {
            return lower(self.ch) == 0;
        };
        if lower(self.ch) != i32::from(make_lower_case(first)) {
            return false;
        }
        let Some((&second, rest)) = rest.split_first() else {
            return true;
        };
        if lower(self.ch_next) != i32::from(make_lower_case(second)) {
            return false;
        }
        for (index, &byte) in rest.iter().enumerate() {
            if make_lower_case(byte)
                != make_lower_case(self.get_relative_char(2 + index as Position, 0))
            {
                return false;
            }
        }
        true
    }
    /// # Safety
    /// `s` must have room for `len` bytes and `len` must not be zero.
    pub unsafe fn get_current_into(&self, s: *mut u8, len: usize) {
        let styler = unsafe { &*self.styler };
        unsafe { styler.get_range_into(styler.get_start_segment(), self.current_pos, s, len) };
    }
    /// # Safety
    /// As [`Self::get_current_into`].
    pub unsafe fn get_current_lowered_into(&self, s: *mut u8, len: usize) {
        let styler = unsafe { &*self.styler };
        unsafe {
            styler.get_range_lowered_into(styler.get_start_segment(), self.current_pos, s, len)
        };
    }
    pub fn get_current(&self) -> Vec<u8> {
        let styler = unsafe { &*self.styler };
        styler.get_range(styler.get_start_segment(), self.current_pos)
    }
    pub fn get_current_lowered(&self) -> Vec<u8> {
        let styler = unsafe { &*self.styler };
        styler.get_range_lowered(styler.get_start_segment(), self.current_pos)
    }
}
