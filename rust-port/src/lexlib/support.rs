//! Document and cursor access for the lexers, on the Rust lexer runtime's
//! `Accessor` and `StyleContext`. The API keeps the shape the lexers had while
//! the native `Accessor` and `StyleContext` still served them.
//!
//! The opaque pointers keep their roles: a source is an [`Accessor`], a word
//! list set is an array of `*const WordList` indexed by slot, and a classifier
//! is a [`WordClassifier`].
use super::{
    accessor::Accessor,
    style_context::StyleContext,
    sub_styles::WordClassifier,
    word_list::WordList,
};
use std::{ffi::c_void, ops::Deref};

/// The `StyleContext` fields a lexer reads, copied out after every move.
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

#[derive(Clone, Copy)]
pub struct Source(pub *mut c_void);

/// The text up to its first NUL, as the native wrappers passed a C string.
fn c_text(text: &[u8]) -> &[u8] {
    text.iter()
        .position(|&byte| byte == 0)
        .map_or(text, |end| &text[..end])
}

unsafe fn words<'a>(words: *const c_void, slot: usize) -> &'a WordList {
    unsafe { &**words.cast::<*const WordList>().add(slot) }
}

pub fn keyword_abridged(list: *const c_void, slot: usize, text: &[u8], marker: u8) -> bool {
    unsafe { words(list, slot) }.in_list_abridged(c_text(text), marker)
}

pub fn keyword_abbreviated(list: *const c_void, slot: usize, text: &[u8], marker: u8) -> bool {
    unsafe { words(list, slot) }.in_list_abbreviated(c_text(text), marker)
}

pub fn classify(classifier: *const c_void, text: &[u8]) -> i32 {
    unsafe { &*classifier.cast::<WordClassifier>() }.value_for(text)
}

pub fn keyword(list: *const c_void, slot: usize, text: &[u8]) -> bool {
    unsafe { words(list, slot) }.in_list(text)
}

pub fn keyword_empty(list: *const c_void, slot: usize) -> bool {
    unsafe { words(list, slot) }.is_empty()
}

pub fn category(ch: i32) -> i32 {
    unsafe extern "C" {
        fn notex_scintilla_category(character: i32) -> u8;
    }
    i32::from(unsafe { notex_scintilla_category(ch) })
}

pub fn xid_start(ch: i32) -> bool {
    unsafe extern "C" {
        fn notex_scintilla_xid_start(character: i32) -> bool;
    }
    unsafe { notex_scintilla_xid_start(ch) }
}

pub fn xid_continue(ch: i32) -> bool {
    unsafe extern "C" {
        fn notex_scintilla_xid_continue(character: i32) -> bool;
    }
    unsafe { notex_scintilla_xid_continue(ch) }
}

/// Lexilla's `IsOperator`.
pub fn operator(ch: i32) -> bool {
    (0..=127).contains(&ch) && b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(ch as u8))
}

impl Source {
    /// The source of an accessor, for lexers that start from one.
    pub fn of(accessor: &mut Accessor) -> Self {
        Self((accessor as *mut Accessor).cast())
    }
    #[inline]
    fn get(self) -> &'static mut Accessor {
        unsafe { &mut *self.0.cast::<Accessor>() }
    }
    pub fn character_width(self, pos: isize) -> isize {
        let mut width = 1;
        self.get()
            .multi_byte_access()
            .get_character_and_width(pos, &mut width);
        width
    }
    pub fn change_lexer_state(self, start: usize, end: usize) {
        self.invalidate(start as isize, end as isize);
    }
    pub fn buffer_style(self, pos: isize) -> i32 {
        self.get().buffer_style_at(pos)
    }
    pub fn invalidate(self, start: isize, end: isize) {
        self.get().change_lexer_state(start, end);
    }
    pub fn indent_with_callback(
        self,
        line: isize,
        callback: unsafe extern "C-unwind" fn(*mut c_void, isize, isize) -> bool,
    ) -> (i32, i32) {
        let mut flags = 0;
        let mut leader = |accessor: &mut Accessor, pos: isize, length: isize| unsafe {
            callback((accessor as *mut Accessor).cast(), pos, length)
        };
        let indent = self.get().indent_amount(line, Some(&mut flags), Some(&mut leader));
        (indent, flags)
    }
    pub fn indicator(self, start: isize, end: isize, indicator: i32, value: i32) {
        self.get().indicator_fill(start, end, indicator, value);
    }
    pub fn byte(self, pos: isize, default: u8) -> u8 {
        self.get().safe_get_char_at(pos, default)
    }
    pub fn length(self) -> usize {
        self.get().length() as usize
    }
    pub fn style(self, pos: isize) -> i32 {
        // The native wrapper returned `StyleAt` (a char) as an int.
        i32::from(self.get().style_at(pos) as i8)
    }
    pub fn line(self, pos: isize) -> isize {
        self.get().get_line(pos)
    }
    pub fn line_start(self, line: isize) -> isize {
        self.get().line_start(line)
    }
    pub fn line_end(self, line: isize) -> isize {
        self.get().line_end(line)
    }
    pub fn level(self, line: isize) -> i32 {
        self.get().level_at(line)
    }
    pub fn set_level(self, line: isize, level: i32) {
        self.get().set_level(line, level);
    }
    pub fn line_state(self, line: isize) -> i32 {
        self.get().get_line_state(line)
    }
    pub fn set_line_state(self, line: isize, state: i32) {
        self.get().set_line_state(line, state);
    }
    pub fn property(self, name: &str, default: i32) -> i32 {
        self.get().get_property_int(name.as_bytes(), default)
    }
    pub fn indent(self, line: isize) -> i32 {
        self.indent_with_flags(line).0
    }
    pub fn indent_with_flags(self, line: isize) -> (i32, i32) {
        let mut flags = 0;
        let indent = self.get().indent_amount(line, Some(&mut flags), None);
        (indent, flags)
    }
    pub fn start_at(self, pos: usize) {
        self.get().start_at(pos);
    }
    pub fn start_segment(self, pos: usize) {
        self.get().start_segment(pos);
    }
    pub fn segment(self) -> usize {
        self.get().get_start_segment()
    }
    pub fn colour_to(self, end: isize, style: i32) {
        self.get().colour_to(end as usize, style);
    }
    pub fn flush(self) {
        self.get().flush();
    }
    pub fn lead(self, ch: u8) -> bool {
        self.get().is_lead_byte(ch)
    }
    pub fn matches(self, pos: isize, text: &[u8]) -> bool {
        text.iter()
            .enumerate()
            .all(|(offset, &ch)| self.byte(pos + offset as isize, b' ') == ch)
    }
    pub fn range(self, start: usize, end: usize, max: usize, lower: bool) -> Vec<u8> {
        let mut buffer = vec![0; max.max(1)];
        let accessor = self.get();
        unsafe {
            if lower {
                accessor.get_range_lowered_into(start, end, buffer.as_mut_ptr(), buffer.len());
            } else {
                accessor.get_range_into(start, end, buffer.as_mut_ptr(), buffer.len());
            }
        }
        buffer.truncate(
            buffer
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(buffer.len()),
        );
        buffer
    }
}

pub struct Context {
    // Owned; a raw pointer because reads through `&self` advance the
    // accessor's buffer, as the native context did.
    raw: *mut StyleContext,
    cursor: Cursor,
}

impl Context {
    #[inline]
    #[expect(clippy::mut_from_ref, reason = "the context is owned through a raw pointer and reads advance it")]
    fn raw(&self) -> &mut StyleContext {
        unsafe { &mut *self.raw }
    }
    fn sync(&mut self) {
        let context = self.raw();
        self.cursor = Cursor {
            current_pos: context.current_pos,
            current_line: context.current_line,
            line_end: context.line_end,
            line_start_next: context.line_start_next,
            width: context.width,
            width_next: context.width_next,
            ch_prev: context.ch_prev,
            ch: context.ch,
            ch_next: context.ch_next,
            state: context.state,
            at_line_start: context.at_line_start,
            at_line_end: context.at_line_end,
            more: context.more(),
        };
    }
    /// The underlying styling context.
    pub fn style_context(&mut self) -> &mut StyleContext {
        self.raw()
    }
    pub fn override_current(&mut self, ch: i32) {
        self.raw().ch = ch;
        self.sync();
    }
    pub fn new(source: Source, start: usize, length: usize, init: i32) -> Self {
        let raw = Box::into_raw(Box::new(unsafe {
            StyleContext::new(start, length, init, source.0.cast())
        }));
        let mut context = Self {
            raw,
            cursor: Cursor::default(),
        };
        context.sync();
        context
    }
    pub fn forward(&mut self, count: isize) {
        self.raw().forward_by(count);
        self.sync();
    }
    pub fn forward_bytes(&mut self, count: isize) {
        self.raw().forward_bytes(count);
        self.sync();
    }
    pub fn change_state(&mut self, style: i32) {
        self.raw().change_state(style);
        self.sync();
    }
    pub fn set_state(&mut self, style: i32) {
        self.raw().set_state(style);
        self.sync();
    }
    pub fn forward_set_state(&mut self, style: i32) {
        self.raw().forward_set_state(style);
        self.sync();
    }
    pub fn complete(&mut self) {
        self.raw().complete();
        self.sync();
    }
    pub fn relative(&self, offset: isize) -> i32 {
        self.raw().get_relative(offset)
    }
    pub fn relative_character(&self, offset: isize) -> i32 {
        self.raw().get_relative_character(offset)
    }
    pub fn matches(&self, text: &[u8]) -> bool {
        self.raw().match_str(c_text(text))
    }
    pub fn matches_ignore_case(&self, text: &[u8]) -> bool {
        self.raw().match_ignore_case(c_text(text))
    }
    pub fn current(&self, max: usize, lower: bool) -> Vec<u8> {
        let mut buffer = vec![0; max.max(1)];
        unsafe {
            if lower {
                self.raw()
                    .get_current_lowered_into(buffer.as_mut_ptr(), buffer.len());
            } else {
                self.raw().get_current_into(buffer.as_mut_ptr(), buffer.len());
            }
        }
        buffer.truncate(
            buffer
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(buffer.len()),
        );
        buffer
    }
    pub fn length_current(&self) -> usize {
        self.raw().length_current() as usize
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        drop(unsafe { Box::from_raw(self.raw) });
    }
}

impl Deref for Context {
    type Target = Cursor;
    fn deref(&self) -> &Cursor {
        &self.cursor
    }
}
