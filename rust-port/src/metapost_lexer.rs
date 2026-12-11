//! MetaPost styling based on the vendored Lexilla lexer by Hans Hagen.
//! Copyright 1998–2003 Neil Hodgson. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    lexer::KEYWORDSET_MAX,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const SPECIAL: i32 = 1;
const GROUP: i32 = 2;
const SYMBOL: i32 = 3;
const COMMAND: i32 = 4;
const TEXT: i32 = 5;
const EXTRA: i32 = 6;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    length: isize,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` a runtime `Accessor` (`Styler` here) and `words`
// the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        length: context.length_current(),
        line_end: context.at_line_end,
        more: context.more(),
    }
}

#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_metapost_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_metapost_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_metapost_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_into(buffer, length) };
}

unsafe fn notex_metapost_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    index >= 0
        && index as usize <= KEYWORDSET_MAX
        && unsafe { &**words.cast::<*const WordList>().add(index as usize) }
            .in_list_cstr(unsafe { CStr::from_ptr(token.cast()) }.to_bytes())
}

unsafe fn notex_metapost_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_metapost_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_metapost_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_metapost_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_metapost(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let styler: *mut Styler = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, 5, styler) }; // SCE_METAPOST_TEXT
    let mut cursor = snapshot(&context);
    let accessor = unsafe { &*styler };
    let process_comment = accessor.get_property_int(b"lexer.metapost.comment.process", 0) == 1;
    let interface = accessor.get_property_int(b"lexer.metapost.interface.default", 1);
    unsafe {
        notex_metapost_lex(
            (&raw mut context).cast(),
            styler.cast(),
            &mut cursor,
            words_pointer(words),
            start as isize + length,
            process_comment,
            interface,
        )
    };
    context.complete();
}

fn fold_metapost(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Styler = accessor;
    unsafe { notex_metapost_fold(accessor.cast(), words_pointer(words), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 50, // SCLEX_METAPOST
    name: c"metapost",
    create: Create::Functions { lexer: lex_metapost, folder: Some(fold_metapost), classes: &[] },
    word_list_descriptions: Some(&[c"MetaPost", c"MetaFun"]),
};

struct Accessor(*mut c_void);

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_metapost_byte(self.0, position) }
    }

    fn line_end(&self, position: isize, byte: u8) -> bool {
        byte == b'\n' || byte == b'\r' && self.byte(position + 1) != b'\n'
    }

    fn interface(&self, end: isize, fallback: i32) -> i32 {
        if self.byte(0) != b'%' {
            return fallback;
        }
        let mut line = [0; 1023];
        for position in 0..end.min(line.len() as isize) {
            let byte = self.byte(position);
            line[position as usize] = byte;
            if self.line_end(position, byte) || position as usize + 1 == line.len() {
                let text = &line[..=position as usize];
                let text = text.split(|&byte| byte == 0).next().unwrap_or_default();
                let contains =
                    |needle: &[u8]| text.windows(needle.len()).any(|part| part == needle);
                return if contains(b"interface=none") {
                    0
                } else if contains(b"interface=metapost") || contains(b"interface=mp") {
                    1
                } else if contains(b"interface=metafun")
                    || self.byte(1) == b'D' && contains(b"%D \\module")
                {
                    2
                } else {
                    fallback
                };
            }
        }
        fallback
    }
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    extra: i32,
    process_comment: bool,
    tex: bool,
    comment: bool,
    string: bool,
    clause: bool,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_metapost_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_metapost_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_metapost_advance(self.context, cursor, style) };
    }

    fn end_line(&mut self, cursor: &mut Cursor) {
        self.paint(cursor, TEXT);
        self.tex = false;
        self.comment = false;
        self.string = false;
        self.clause = false;
    }

    fn finish_word(&mut self, cursor: &mut Cursor) {
        let mut token = [0; 100];
        unsafe { notex_metapost_token(self.context, token.as_mut_ptr(), token.len()) };
        let word = token.split(|&byte| byte == 0).next().unwrap_or_default();
        let style = match word {
            b"btex" | b"verbatimtex" => {
                self.tex = true;
                GROUP
            }
            b"etex" if self.tex => {
                self.tex = false;
                GROUP
            }
            _ if self.tex => TEXT,
            _ if unsafe { notex_metapost_word(self.words, 0, token.as_ptr()) } => COMMAND,
            _ if unsafe { notex_metapost_word(self.words, self.extra, token.as_ptr()) } => EXTRA,
            _ => TEXT,
        };
        self.change(cursor, style);
    }

    fn step(&mut self, cursor: &mut Cursor) {
        if self.clause {
            self.paint(cursor, TEXT);
            self.clause = false;
        }
        if self.comment {
            if cursor.line_end {
                self.end_line(cursor);
            }
            return;
        }
        if self.string {
            if cursor.current == i32::from(b'"') {
                self.paint(cursor, SPECIAL);
                self.advance(cursor, TEXT);
                self.string = false;
            } else if cursor.line_end {
                self.end_line(cursor);
            }
            return;
        }
        let current = u8::try_from(cursor.current).unwrap_or_default();
        let identifier = current.is_ascii_alphabetic() || current == b'_';
        if !identifier && cursor.length > 0 && cursor.state == COMMAND {
            self.finish_word(cursor);
        }
        match current {
            b'%' if !self.tex => {
                self.paint(cursor, SYMBOL);
                self.advance(cursor, DEFAULT);
                self.comment = !self.process_comment;
            }
            b'"' if !self.tex => {
                self.paint(cursor, SPECIAL);
                if cursor.next != i32::from(b'"') {
                    self.advance(cursor, TEXT);
                }
                self.string = true;
            }
            b':' if !self.tex && cursor.next != i32::from(b'=') => {
                self.paint(cursor, COMMAND);
                self.clause = true;
            }
            b'[' | b']' | b'(' | b')' | b':' | b'=' | b'<' | b'>' | b'{' | b'}' | b'\''
                if !self.tex =>
            {
                self.paint(cursor, SPECIAL);
            }
            b';' | b'$' | b'@' | b'#' if !self.tex => self.paint(cursor, GROUP),
            b'.' | b'-' | b'+' | b'/' | b'*' | b',' | b'|' | b'`' | b'!' | b'?' | b'^' | b'&'
                if !self.tex =>
            {
                self.paint(cursor, SYMBOL);
            }
            _ if identifier => {
                if cursor.state != COMMAND {
                    self.paint(cursor, TEXT);
                    self.change(cursor, COMMAND);
                }
            }
            b'%'
            | b'"'
            | b'['
            | b']'
            | b'('
            | b')'
            | b':'
            | b'='
            | b'<'
            | b'>'
            | b'{'
            | b'}'
            | b'\''
            | b';'
            | b'$'
            | b'@'
            | b'#'
            | b'.'
            | b'-'
            | b'+'
            | b'/'
            | b'*'
            | b','
            | b'|'
            | b'`'
            | b'!'
            | b'?'
            | b'^'
            | b'&'
            | b'0'..=b'9' => self.paint(cursor, TEXT),
            _ if cursor.line_end => self.end_line(cursor),
            _ => self.paint(cursor, TEXT),
        }
    }
}

unsafe fn notex_metapost_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    end: isize,
    process_comment: bool,
    interface: i32,
) {
    if !cursor.more {
        return;
    }
    let mut lexer = Lexer {
        context,
        words,
        extra: Accessor(accessor)
            .interface(end, interface)
            .saturating_sub(1),
        process_comment,
        tex: false,
        comment: false,
        string: false,
        clause: false,
    };
    loop {
        let last = !cursor.more;
        lexer.step(cursor);
        lexer.advance(cursor, -1);
        if last {
            break;
        }
    }
}

unsafe fn notex_metapost_fold(
    accessor: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let handle = accessor;
    let accessor = Accessor(handle);
    let mut line = unsafe { notex_metapost_line(handle, start) };
    let mut previous = unsafe { notex_metapost_level(handle, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    for position in start..end {
        let byte = accessor.byte(position);
        if position == 0
            || matches!(
                accessor.byte(position - 1),
                b'\r' | b'\n' | b' ' | b'(' | b'$'
            )
        {
            let mut token = [0; 101];
            for (offset, slot) in token[..100].iter_mut().enumerate() {
                let byte = accessor.byte(position + offset as isize);
                if !byte.is_ascii_alphabetic() {
                    break;
                }
                *slot = byte;
            }
            if unsafe { notex_metapost_word(words, 3, token.as_ptr()) } {
                current += 1;
            } else if unsafe { notex_metapost_word(words, 4, token.as_ptr()) } {
                current -= 1;
            }
        }
        if accessor.line_end(position, byte) {
            let mut level = previous;
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if current > previous && visible {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_metapost_level(handle, line) } {
                unsafe { notex_metapost_set_level(handle, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        visible |= !matches!(byte, b'\t'..=b'\r' | b' ');
    }
    let flags = unsafe { notex_metapost_level(handle, line) } & !FOLD_MASK;
    unsafe { notex_metapost_set_level(handle, line, previous | flags) };
}
