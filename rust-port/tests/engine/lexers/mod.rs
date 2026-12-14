//! The lexers against what the original Lexilla did: styles, folds, line states and
//! indicators of every text, styled whole, line by line, cut in two and after an edit.
//! `single.rs` has the texts of the lexers that were ported one by one, `suites.rs` those
//! of `tests/lexer_fixtures/*.json`. `setups.txt` holds the keywords and properties that
//! the option numbers of `single.rs` stand for.

/// An example of Lexilla, as bytes that do not depend on the checkout it comes from.
macro_rules! example {
    ($path:literal) => {
        crate::engine_tests::lexers::with_crlf(include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/", $path))).leak()
    };
}

mod families;
mod single;
mod suites;

use super::recorded::{Digest, Recorded};
use crate::lexlib::document::{IDocument, IDocumentVtbl, Position};
use crate::lexlib::lexer::{ILexer5Vtbl, LexerObject};
use crate::lexlib::registry;
use crate::sci::uni_conversion::{unicode_from_utf8, utf8_classify, UTF8_MASK_INVALID, UTF8_MASK_WIDTH};
use std::ffi::{c_char, CStr, CString};

const FOLD_LEVEL_BASE: i32 = 0x400;

/// The pinned archive has the examples with LF and a Git checkout on Windows with CRLF.
/// The answers of the original are those for CRLF.
fn with_crlf(example: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(example.len());
    for &byte in example {
        if byte == b'\n' && text.last() != Some(&b'\r') {
            text.push(b'\r');
        }
        text.push(byte);
    }
    text
}

/// A lexer behind the interface through which plugins and the editor use it.
pub(super) struct Handle(*mut LexerObject);

impl Handle {
    pub(super) fn new(symbol: &str) -> Self {
        Self(registry::find(symbol).unwrap_or_else(|| panic!("no lexer {symbol}")).create().cast())
    }

    fn table(&self) -> &ILexer5Vtbl {
        unsafe { &**self.0.cast::<*const ILexer5Vtbl>() }
    }

    pub(super) fn words(&self, slot: i32, words: &str) -> isize {
        let words = CString::new(words).unwrap();
        unsafe { (self.table().word_list_set)(self.0, slot, words.as_ptr()) }
    }

    pub(super) fn property(&self, name: &str, value: &str) -> isize {
        let (name, value) = (CString::new(name).unwrap(), CString::new(value).unwrap());
        unsafe { (self.table().property_set)(self.0, name.as_ptr(), value.as_ptr()) }
    }

    pub(super) fn sub_style(&self, base: i32, identifiers: &str) -> i32 {
        let style = unsafe { (self.table().allocate_sub_styles)(self.0, base, 1) };
        if style >= 0 {
            let identifiers = CString::new(identifiers).unwrap();
            unsafe { (self.table().set_identifiers)(self.0, style, identifiers.as_ptr()) };
        }
        style
    }

    /// What the lexer says of itself.
    pub(super) fn describe(&self, log: &mut Digest) {
        let (table, this) = (self.table(), self.0);
        let text = |log: &mut Digest, text: *const c_char| log.text((!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_bytes()));
        unsafe {
            log.add((table.version)(this));
            log.add((table.get_identifier)(this));
            log.add((table.line_end_types_supported)(this));
            text(log, (table.get_name)(this));
            text(log, (table.property_names)(this));
            text(log, (table.describe_word_list_sets)(this));
            text(log, (table.get_sub_style_bases)(this));
            let styles = (table.named_styles)(this);
            log.add(styles);
            for style in 0..styles {
                text(log, (table.name_of_style)(this, style));
                text(log, (table.tags_of_style)(this, style));
                text(log, (table.description_of_style)(this, style));
            }
        }
    }

    /// What the lexer says of a property after it is set.
    fn describe_property(&self, name: &str, log: &mut Digest) {
        let name = CString::new(name).unwrap();
        let text = |text: *const c_char| (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_bytes());
        unsafe {
            log.add((self.table().property_type)(self.0, name.as_ptr()));
            log.text(text((self.table().property_get)(self.0, name.as_ptr())));
            log.text(text((self.table().describe_property)(self.0, name.as_ptr())));
        }
    }

    pub(super) fn lex(&self, text: &mut Text, start: usize, end: usize, initial: i32) {
        unsafe { (self.table().lex)(self.0, start, end as isize - start as isize, initial, text.interface()) }
    }

    pub(super) fn fold(&self, text: &mut Text, start: usize, end: usize, initial: i32) {
        unsafe { (self.table().fold)(self.0, start, end as isize - start as isize, initial, text.interface()) }
    }

    /// Styles and folds a range that begins in the style before it.
    pub(super) fn style(&self, text: &mut Text, start: usize, end: usize) {
        let initial = if start > 0 { i32::from(text.styles[start - 1] as c_char) } else { 0 };
        self.lex(text, start, end, initial);
        self.fold(text, start, end, initial);
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { (self.table().release)(self.0) }
    }
}

/// A UTF-8 text with everything that a lexer sets on it. It is not the editor's document,
/// so that a lexer can be given ranges and states that the editor would not give it.
#[repr(C)]
pub(super) struct Text {
    interface: IDocument,
    /// With a NUL at the end.
    bytes: Vec<u8>,
    pub(super) styles: Vec<u8>,
    starts: Vec<usize>,
    ends: Vec<usize>,
    pub(super) levels: Vec<i32>,
    states: Vec<i32>,
    indicators: Vec<i32>,
    changes: Vec<(isize, isize)>,
    end_styled: usize,
    /// Shift-JIS lead bytes, for a lexer that asks for them.
    pub(super) double_byte: bool,
}

impl Text {
    /// `following` lets a lexer also set the fold level of the line after the last one.
    pub(super) fn new(text: &[u8], following: bool) -> Self {
        let (mut starts, mut ends) = (vec![0], Vec::new());
        for (at, &byte) in text.iter().enumerate() {
            if byte == b'\n' || (byte == b'\r' && text.get(at + 1) != Some(&b'\n')) {
                ends.push(if byte == b'\n' && at > 0 && text[at - 1] == b'\r' { at - 1 } else { at });
                starts.push(at + 1);
            }
        }
        ends.push(text.len());
        let mut bytes = text.to_vec();
        bytes.push(0);
        Self {
            interface: IDocument { vtbl: &VTABLE },
            styles: vec![0; bytes.len()],
            levels: vec![FOLD_LEVEL_BASE; starts.len() + usize::from(following)],
            states: vec![0; starts.len()],
            indicators: vec![0; text.len()],
            changes: Vec::new(),
            end_styled: 0,
            double_byte: false,
            bytes,
            starts,
            ends,
        }
    }

    fn interface(&mut self) -> *mut IDocument {
        std::ptr::from_mut(self).cast()
    }

    pub(super) fn len(&self) -> usize {
        self.bytes.len() - 1
    }

    pub(super) fn lines(&self) -> usize {
        self.starts.len()
    }

    pub(super) fn line_start(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or(self.len())
    }

    pub(super) fn line_end(&self, line: usize) -> usize {
        self.ends.get(line).copied().unwrap_or(self.len())
    }

    fn line_of(&self, position: isize) -> usize {
        self.starts.partition_point(|&start| start as isize <= position.max(0)) - 1
    }

    fn fill(&mut self, length: usize, style: impl Fn(usize) -> u8) {
        let end = (self.end_styled + length).min(self.styles.len());
        for at in self.end_styled..end {
            self.styles[at] = style(at - self.end_styled);
        }
        self.end_styled += length;
    }

    pub(super) fn digest(&self, log: &mut Digest) {
        log.bytes(&self.styles[..self.len()]);
        for values in [&self.levels, &self.states] {
            log.add(values.len());
            values.iter().for_each(|&value| log.add(value));
        }
        for (at, &value) in self.indicators.iter().enumerate().filter(|(_, value)| **value != 0) {
            log.add(at);
            log.add(value);
        }
        log.add(self.changes.len());
        for &(start, end) in &self.changes {
            log.add(start);
            log.add(end);
        }
    }
}

type This = *const IDocument;

unsafe fn text<'a>(this: This) -> &'a Text {
    unsafe { &*this.cast() }
}

unsafe fn text_mut<'a>(this: *mut IDocument) -> &'a mut Text {
    unsafe { &mut *this.cast() }
}

static VTABLE: IDocumentVtbl = {
    unsafe extern "system-unwind" fn version(_: This) -> i32 {
        // dvRelease4
        2
    }
    unsafe extern "system-unwind" fn set_error_status(_: *mut IDocument, _: i32) {}
    unsafe extern "system-unwind" fn length(this: This) -> Position {
        unsafe { text(this) }.len() as isize
    }
    /// Zeros where there is no text.
    unsafe extern "system-unwind" fn get_char_range(this: This, buffer: *mut c_char, position: Position, length: Position) {
        let text = unsafe { text(this) };
        for offset in 0..length {
            let at = position + offset;
            let byte = if at >= 0 && at < text.len() as isize { text.bytes[at as usize] } else { 0 };
            unsafe { buffer.offset(offset).write(byte as c_char) };
        }
    }
    unsafe extern "system-unwind" fn style_at(this: This, position: Position) -> c_char {
        let text = unsafe { text(this) };
        if position >= 0 && position < text.len() as isize { text.styles[position as usize] as c_char } else { 0 }
    }
    unsafe extern "system-unwind" fn line_from_position(this: This, position: Position) -> Position {
        unsafe { text(this) }.line_of(position) as isize
    }
    unsafe extern "system-unwind" fn line_start(this: This, line: Position) -> Position {
        usize::try_from(line).map_or(0, |line| unsafe { text(this) }.line_start(line) as isize)
    }
    unsafe extern "system-unwind" fn get_level(this: This, line: Position) -> i32 {
        usize::try_from(line).ok().and_then(|line| unsafe { text(this) }.levels.get(line).copied()).unwrap_or(FOLD_LEVEL_BASE)
    }
    unsafe extern "system-unwind" fn set_level(this: *mut IDocument, line: Position, level: i32) -> i32 {
        let place = usize::try_from(line).ok().and_then(|line| unsafe { text_mut(this) }.levels.get_mut(line));
        place.map_or(level, |place| std::mem::replace(place, level))
    }
    unsafe extern "system-unwind" fn get_line_state(this: This, line: Position) -> i32 {
        usize::try_from(line).ok().and_then(|line| unsafe { text(this) }.states.get(line).copied()).unwrap_or(0)
    }
    unsafe extern "system-unwind" fn set_line_state(this: *mut IDocument, line: Position, state: i32) -> i32 {
        let place = usize::try_from(line).ok().and_then(|line| unsafe { text_mut(this) }.states.get_mut(line));
        place.map_or(state, |place| std::mem::replace(place, state))
    }
    unsafe extern "system-unwind" fn start_styling(this: *mut IDocument, position: Position) {
        unsafe { text_mut(this) }.end_styled = usize::try_from(position).expect("styling before the text");
    }
    unsafe extern "system-unwind" fn set_style_for(this: *mut IDocument, length: Position, style: c_char) -> bool {
        unsafe { text_mut(this) }.fill(usize::try_from(length).expect("a negative length"), |_| style as u8);
        true
    }
    unsafe extern "system-unwind" fn set_styles(this: *mut IDocument, length: Position, styles: *const c_char) -> bool {
        let length = usize::try_from(length).expect("a negative length");
        if length > 0 {
            let styles = unsafe { std::slice::from_raw_parts(styles.cast::<u8>(), length) };
            unsafe { text_mut(this) }.fill(length, |at| styles[at]);
        }
        true
    }
    unsafe extern "system-unwind" fn decoration_set_current_indicator(_: *mut IDocument, _: i32) {}
    unsafe extern "system-unwind" fn decoration_fill_range(this: *mut IDocument, position: Position, value: i32, length: Position) {
        let text = unsafe { text_mut(this) };
        if position >= 0 && position <= text.len() as isize && length > 0 {
            let end = ((position + length) as usize).min(text.len());
            text.indicators[position as usize..end].fill(value);
        }
    }
    unsafe extern "system-unwind" fn change_lexer_state(this: *mut IDocument, start: Position, end: Position) {
        unsafe { text_mut(this) }.changes.push((start, end));
    }
    unsafe extern "system-unwind" fn code_page(this: This) -> i32 {
        if unsafe { text(this) }.double_byte { 932 } else { 65001 }
    }
    unsafe extern "system-unwind" fn is_dbcs_lead_byte(this: This, ch: c_char) -> bool {
        unsafe { text(this) }.double_byte && matches!(ch as u8, 0x81..=0x9F | 0xE0..=0xFC)
    }
    unsafe extern "system-unwind" fn buffer_pointer(this: *mut IDocument) -> *const c_char {
        unsafe { text(this) }.bytes.as_ptr().cast()
    }
    unsafe extern "system-unwind" fn get_line_indentation(_: *mut IDocument, _: Position) -> i32 {
        0
    }
    unsafe extern "system-unwind" fn line_end(this: This, line: Position) -> Position {
        usize::try_from(line).map_or(0, |line| unsafe { text(this) }.line_end(line) as isize)
    }
    unsafe extern "system-unwind" fn get_relative_position(this: This, start: Position, offset: Position) -> Position {
        let text = unsafe { text(this) };
        let mut position = start;
        for _ in offset..0 {
            if position <= 0 {
                return -1;
            }
            position -= 1;
            while position > 0 && text.bytes[position as usize] & 0xC0 == 0x80 {
                position -= 1;
            }
        }
        for _ in 0..offset {
            let mut width = 0;
            unsafe { get_character_and_width(this, position, &mut width) };
            position += width;
        }
        position
    }
    unsafe extern "system-unwind" fn get_character_and_width(this: This, position: Position, width: *mut Position) -> i32 {
        let text = unsafe { text(this) };
        let set_width = |value: i32| {
            if !width.is_null() {
                unsafe { *width = value as isize };
            }
        };
        set_width(1);
        if position < 0 || position >= text.len() as isize {
            return 0;
        }
        let rest = &text.bytes[position as usize..text.len()];
        if rest[0] < 0x80 {
            return i32::from(rest[0]);
        }
        let class = utf8_classify(rest);
        if class & UTF8_MASK_INVALID != 0 {
            return 0xDC80 + i32::from(rest[0]);
        }
        set_width(class & UTF8_MASK_WIDTH);
        unicode_from_utf8(rest) as i32
    }
    IDocumentVtbl {
        version,
        set_error_status,
        length,
        get_char_range,
        style_at,
        line_from_position,
        line_start,
        get_level,
        set_level,
        get_line_state,
        set_line_state,
        start_styling,
        set_style_for,
        set_styles,
        decoration_set_current_indicator,
        decoration_fill_range,
        change_lexer_state,
        code_page,
        is_dbcs_lead_byte,
        buffer_pointer,
        get_line_indentation,
        line_end,
        get_relative_position,
        get_character_and_width,
    }
};

#[derive(Clone, Copy, Debug)]
pub(super) enum Mode {
    Whole,
    Lines,
    Partial,
    Edited,
}

/// Styles a text in one of the modes and adds what is on it after every step. A step that
/// `skip` names by its end is left out.
fn run(lexer: &Handle, text: &mut Text, mode: Mode, splits: &[usize], edit: Option<usize>, skip: &dyn Fn(usize) -> bool, log: &mut Digest) {
    let following = text.levels.len() > text.starts.len();
    let length = text.len();
    let range = |text: &mut Text, start: usize, end: usize, log: &mut Digest| {
        if !skip(end) {
            lexer.style(text, start, end);
            text.digest(log);
        }
    };
    match mode {
        Mode::Whole => range(text, 0, length, log),
        Mode::Lines => {
            for line in 0..text.lines() {
                let (start, end) = (text.line_start(line), text.line_start(line + 1));
                range(text, start, end, log);
            }
        }
        Mode::Partial => {
            for &split in splits.iter().filter(|&&split| split < length) {
                range(text, 0, split, log);
                range(text, split, length, log);
            }
            range(text, 0, length, log);
        }
        Mode::Edited => {
            range(text, 0, length, log);
            // Replaces a byte of a token without changing the lines and styles again from
            // there with the same lexer.
            let Some(edit) = edit else { return };
            let mut bytes = text.bytes[..length].to_vec();
            bytes[edit] = if bytes[edit] == b'0' { b'x' } else { b'0' };
            let mut edited = Text::new(&bytes, following);
            edited.styles.clone_from(&text.styles);
            edited.styles[edit] = 0;
            edited.levels.clone_from(&text.levels);
            edited.states.clone_from(&text.states);
            edited.indicators.clone_from(&text.indicators);
            let start = edited.line_start(edited.line_of(edit as isize));
            range(&mut edited, start, length, log);
        }
    }
}

/// A letter or digit in the second half of the text, to edit.
fn editable(text: &[u8]) -> Option<usize> {
    let half = text.len() / 2;
    text[half..].iter().position(u8::is_ascii_alphanumeric).map(|at| half + at)
}
