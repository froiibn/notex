//! Native document and cursor access shared by the Rust Lexilla ports.
//! The native side owns document storage and the existing lexer ABI.

#![allow(dead_code)]

use std::{ffi::c_void, ops::Deref};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Cursor {
    pub current_pos: usize,
    pub current_line: isize,
    pub line_end: isize,
    pub line_start_next: isize,
    pub width: isize,
    pub width_next: isize,
    pub ch_prev: i32,
    pub ch: i32,
    pub ch_next: i32,
    pub state: i32,
    pub at_line_start: bool,
    pub at_line_end: bool,
    pub more: bool,
}

unsafe extern "C-unwind" {
    fn notex_lexer_keyword_abridged(
        words: *const c_void,
        slot: usize,
        text: *const u8,
        length: usize,
        marker: u8,
    ) -> bool;
    fn notex_lexer_character_width(source: *mut c_void, pos: isize) -> isize;
    fn notex_lexer_keyword_abbreviated(
        words: *const c_void,
        slot: usize,
        text: *const u8,
        length: usize,
        marker: u8,
    ) -> bool;
    fn notex_lexer_buffer_style(source: *mut c_void, pos: isize) -> i32;
    fn notex_lexer_classify(classifier: *const c_void, text: *const u8, length: usize) -> i32;
    fn notex_lexer_invalidate(source: *mut c_void, start: isize, end: isize);
    fn notex_lexer_context_override(context: *mut c_void, ch: i32, cursor: *mut Cursor);
    fn notex_lexer_category(ch: i32) -> i32;
    fn notex_lexer_keyword_empty(words: *const c_void, slot: usize) -> bool;
    fn notex_lexer_xid_start(ch: i32) -> bool;
    fn notex_lexer_xid_continue(ch: i32) -> bool;
    fn notex_lexer_indent_callback(
        source: *mut c_void,
        line: isize,
        flags: *mut i32,
        callback: unsafe extern "C-unwind" fn(*mut c_void, isize, isize) -> bool,
    ) -> i32;
    fn notex_lexer_indicator(
        source: *mut c_void,
        start: isize,
        end: isize,
        indicator: i32,
        value: i32,
    );
    fn notex_lexer_byte(source: *mut c_void, pos: isize, default: u8) -> u8;
    fn notex_lexer_length(source: *mut c_void) -> usize;
    fn notex_lexer_style(source: *mut c_void, pos: isize) -> i32;
    fn notex_lexer_line(source: *mut c_void, pos: isize) -> isize;
    fn notex_lexer_line_start(source: *mut c_void, line: isize) -> isize;
    fn notex_lexer_line_end(source: *mut c_void, line: isize) -> isize;
    fn notex_lexer_level(source: *mut c_void, line: isize) -> i32;
    fn notex_lexer_set_level(source: *mut c_void, line: isize, level: i32);
    fn notex_lexer_line_state(source: *mut c_void, line: isize) -> i32;
    fn notex_lexer_set_line_state(source: *mut c_void, line: isize, state: i32);
    fn notex_lexer_property(
        source: *mut c_void,
        key: *const u8,
        length: usize,
        default: i32,
    ) -> i32;
    fn notex_lexer_indent(source: *mut c_void, line: isize, flags: *mut i32) -> i32;
    fn notex_lexer_start_at(source: *mut c_void, pos: usize);
    fn notex_lexer_start_segment(source: *mut c_void, pos: usize);
    fn notex_lexer_segment(source: *mut c_void) -> usize;
    fn notex_lexer_colour_to(source: *mut c_void, pos: isize, style: i32);
    fn notex_lexer_flush(source: *mut c_void);
    fn notex_lexer_lead(source: *mut c_void, ch: u8) -> bool;
    fn notex_lexer_range(
        source: *mut c_void,
        start: usize,
        end: usize,
        buffer: *mut u8,
        max: usize,
        lower: bool,
    );
    fn notex_lexer_keyword(
        words: *const c_void,
        slot: usize,
        text: *const u8,
        length: usize,
    ) -> bool;
    fn notex_lexer_context_new(
        source: *mut c_void,
        start: usize,
        length: usize,
        style: i32,
        cursor: *mut Cursor,
    ) -> *mut c_void;
    fn notex_lexer_context_delete(context: *mut c_void);
    fn notex_lexer_context_forward(
        context: *mut c_void,
        count: isize,
        bytes: bool,
        cursor: *mut Cursor,
    );
    fn notex_lexer_context_state(
        context: *mut c_void,
        state: i32,
        action: i32,
        cursor: *mut Cursor,
    );
    fn notex_lexer_context_complete(context: *mut c_void, cursor: *mut Cursor);
    fn notex_lexer_context_relative(context: *mut c_void, offset: isize, characters: bool) -> i32;
    fn notex_lexer_context_match(
        context: *mut c_void,
        text: *const u8,
        length: usize,
        ignore_case: bool,
    ) -> bool;
    fn notex_lexer_context_current(
        context: *mut c_void,
        buffer: *mut u8,
        length: usize,
        lower: bool,
    );
    fn notex_lexer_context_length(context: *mut c_void) -> usize;
}

#[derive(Clone, Copy)]
pub struct Source(pub *mut c_void);

pub fn keyword_abridged(words: *const c_void, slot: usize, text: &[u8], marker: u8) -> bool {
    unsafe { notex_lexer_keyword_abridged(words, slot, text.as_ptr(), text.len(), marker) }
}

pub fn keyword_abbreviated(words: *const c_void, slot: usize, text: &[u8], marker: u8) -> bool {
    unsafe { notex_lexer_keyword_abbreviated(words, slot, text.as_ptr(), text.len(), marker) }
}

pub fn classify(classifier: *const c_void, text: &[u8]) -> i32 {
    unsafe { notex_lexer_classify(classifier, text.as_ptr(), text.len()) }
}

impl Source {
    pub fn character_width(self, pos: isize) -> isize {
        unsafe { notex_lexer_character_width(self.0, pos) }
    }
    pub fn change_lexer_state(self, start: usize, end: usize) {
        self.invalidate(start as isize, end as isize);
    }
    pub fn buffer_style(self, pos: isize) -> i32 {
        unsafe { notex_lexer_buffer_style(self.0, pos) }
    }
    pub fn invalidate(self, start: isize, end: isize) {
        unsafe { notex_lexer_invalidate(self.0, start, end) }
    }
    pub fn indent_with_callback(
        self,
        line: isize,
        callback: unsafe extern "C-unwind" fn(*mut c_void, isize, isize) -> bool,
    ) -> (i32, i32) {
        let mut flags = 0;
        let indent = unsafe { notex_lexer_indent_callback(self.0, line, &mut flags, callback) };
        (indent, flags)
    }
    pub fn indicator(self, start: isize, end: isize, indicator: i32, value: i32) {
        unsafe { notex_lexer_indicator(self.0, start, end, indicator, value) }
    }
    pub fn byte(self, pos: isize, default: u8) -> u8 {
        unsafe { notex_lexer_byte(self.0, pos, default) }
    }
    pub fn length(self) -> usize {
        unsafe { notex_lexer_length(self.0) }
    }
    pub fn style(self, pos: isize) -> i32 {
        unsafe { notex_lexer_style(self.0, pos) }
    }
    pub fn line(self, pos: isize) -> isize {
        unsafe { notex_lexer_line(self.0, pos) }
    }
    pub fn line_start(self, line: isize) -> isize {
        unsafe { notex_lexer_line_start(self.0, line) }
    }
    pub fn line_end(self, line: isize) -> isize {
        unsafe { notex_lexer_line_end(self.0, line) }
    }
    pub fn level(self, line: isize) -> i32 {
        unsafe { notex_lexer_level(self.0, line) }
    }
    pub fn set_level(self, line: isize, level: i32) {
        unsafe { notex_lexer_set_level(self.0, line, level) }
    }
    pub fn line_state(self, line: isize) -> i32 {
        unsafe { notex_lexer_line_state(self.0, line) }
    }
    pub fn set_line_state(self, line: isize, state: i32) {
        unsafe { notex_lexer_set_line_state(self.0, line, state) }
    }
    pub fn property(self, name: &str, default: i32) -> i32 {
        unsafe { notex_lexer_property(self.0, name.as_ptr(), name.len(), default) }
    }
    pub fn indent(self, line: isize) -> i32 {
        self.indent_with_flags(line).0
    }
    pub fn indent_with_flags(self, line: isize) -> (i32, i32) {
        let mut flags = 0;
        let indent = unsafe { notex_lexer_indent(self.0, line, &mut flags) };
        (indent, flags)
    }
    pub fn start_at(self, pos: usize) {
        unsafe { notex_lexer_start_at(self.0, pos) }
    }
    pub fn start_segment(self, pos: usize) {
        unsafe { notex_lexer_start_segment(self.0, pos) }
    }
    pub fn segment(self) -> usize {
        unsafe { notex_lexer_segment(self.0) }
    }
    pub fn colour_to(self, end: isize, style: i32) {
        unsafe { notex_lexer_colour_to(self.0, end, style) }
    }
    pub fn flush(self) {
        unsafe { notex_lexer_flush(self.0) }
    }
    pub fn lead(self, ch: u8) -> bool {
        unsafe { notex_lexer_lead(self.0, ch) }
    }
    pub fn matches(self, pos: isize, text: &[u8]) -> bool {
        text.iter()
            .enumerate()
            .all(|(offset, &ch)| self.byte(pos + offset as isize, b' ') == ch)
    }
    pub fn range(self, start: usize, end: usize, max: usize, lower: bool) -> Vec<u8> {
        let mut buffer = vec![0; max.max(1)];
        unsafe { notex_lexer_range(self.0, start, end, buffer.as_mut_ptr(), buffer.len(), lower) };
        buffer.truncate(
            buffer
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(buffer.len()),
        );
        buffer
    }
}

pub fn keyword(words: *const c_void, slot: usize, text: &[u8]) -> bool {
    unsafe { notex_lexer_keyword(words, slot, text.as_ptr(), text.len()) }
}

pub fn keyword_empty(words: *const c_void, slot: usize) -> bool {
    unsafe { notex_lexer_keyword_empty(words, slot) }
}

pub fn category(ch: i32) -> i32 {
    unsafe { notex_lexer_category(ch) }
}

pub fn xid_start(ch: i32) -> bool {
    unsafe { notex_lexer_xid_start(ch) }
}
pub fn xid_continue(ch: i32) -> bool {
    unsafe { notex_lexer_xid_continue(ch) }
}
pub fn operator(ch: i32) -> bool {
    (0..=127).contains(&ch) && b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(ch as u8))
}

pub struct Context {
    raw: *mut c_void,
    cursor: Cursor,
}

impl Context {
    pub fn override_current(&mut self, ch: i32) {
        unsafe { notex_lexer_context_override(self.raw, ch, &mut self.cursor) }
    }
    pub fn new(source: Source, start: usize, length: usize, init: i32) -> Self {
        let mut cursor = Cursor::default();
        let raw = unsafe { notex_lexer_context_new(source.0, start, length, init, &mut cursor) };
        Self { raw, cursor }
    }
    pub fn forward(&mut self, count: isize) {
        unsafe { notex_lexer_context_forward(self.raw, count, false, &mut self.cursor) }
    }
    pub fn forward_bytes(&mut self, count: isize) {
        unsafe { notex_lexer_context_forward(self.raw, count, true, &mut self.cursor) }
    }
    pub fn change_state(&mut self, style: i32) {
        unsafe { notex_lexer_context_state(self.raw, style, 0, &mut self.cursor) }
    }
    pub fn set_state(&mut self, style: i32) {
        unsafe { notex_lexer_context_state(self.raw, style, 1, &mut self.cursor) }
    }
    pub fn forward_set_state(&mut self, style: i32) {
        unsafe { notex_lexer_context_state(self.raw, style, 2, &mut self.cursor) }
    }
    pub fn complete(&mut self) {
        unsafe { notex_lexer_context_complete(self.raw, &mut self.cursor) }
    }
    pub fn relative(&self, offset: isize) -> i32 {
        unsafe { notex_lexer_context_relative(self.raw, offset, false) }
    }
    pub fn relative_character(&self, offset: isize) -> i32 {
        unsafe { notex_lexer_context_relative(self.raw, offset, true) }
    }
    pub fn matches(&self, text: &[u8]) -> bool {
        unsafe { notex_lexer_context_match(self.raw, text.as_ptr(), text.len(), false) }
    }
    pub fn matches_ignore_case(&self, text: &[u8]) -> bool {
        unsafe { notex_lexer_context_match(self.raw, text.as_ptr(), text.len(), true) }
    }
    pub fn current(&self, max: usize, lower: bool) -> Vec<u8> {
        let mut buffer = vec![0; max.max(1)];
        unsafe { notex_lexer_context_current(self.raw, buffer.as_mut_ptr(), buffer.len(), lower) };
        buffer.truncate(
            buffer
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(buffer.len()),
        );
        buffer
    }
    pub fn length_current(&self) -> usize {
        unsafe { notex_lexer_context_length(self.raw) }
    }
}

impl Deref for Context {
    type Target = Cursor;
    fn deref(&self) -> &Cursor {
        &self.cursor
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe { notex_lexer_context_delete(self.raw) }
    }
}
