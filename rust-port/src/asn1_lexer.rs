//! ASN.1 lexer state machine based on the vendored Lexilla implementation.
//! Original lexer Copyright 2004 by Herr Pfarrer. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const IDENTIFIER: i32 = 2;
const STRING: i32 = 3;
const OID: i32 = 4;
const SCALAR: i32 = 5;
const WORD_STYLES: [i32; 4] = [6, 7, 8, 9];
const OPERATOR: i32 = 10;

#[repr(C)]
struct Cursor {
    state: i32,
    previous: i32,
    current: i32,
    next: i32,
    more: bool,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext` and the module's `WordList *` array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        more: context.more(),
    }
}

unsafe fn notex_asn1_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_asn1_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_asn1_word(context: *mut c_void, words: *const c_void) -> u32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut word = [0u8; 100];
    unsafe { context.get_current_into(word.as_mut_ptr(), word.len()) };
    let words = words.cast::<*const WordList>();
    for slot in 0..4 {
        if unsafe { &**words.add(slot) }.in_list_cstr(&word) {
            return slot as u32;
        }
    }
    4
}

struct Context<'a> {
    native: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Context<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_asn1_state(self.native, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_asn1_advance(self.native, self.cursor, style) };
    }

    fn begin_token(&mut self) {
        let style = match byte(self.cursor.current) {
            Some(b'-') if byte(self.cursor.next) == Some(b'-') => COMMENT,
            Some(b'"') => STRING,
            Some(value) if value.is_ascii_digit() => SCALAR,
            Some(value) if identifier(value) => IDENTIFIER,
            Some(b':') => OPERATOR,
            _ => return,
        };
        self.set(style);
    }

    fn finish_identifier(&mut self) {
        let slot = unsafe { notex_asn1_word(self.native, self.words) };
        if let Some(&style) = WORD_STYLES.get(slot as usize) {
            unsafe { notex_asn1_state(self.native, style, false) };
        }
        self.set(DEFAULT);
    }

    fn assignment(&mut self) {
        match byte(self.cursor.current) {
            Some(b'{') => {
                while self.cursor.more {
                    let current = byte(self.cursor.current);
                    let previous = byte(self.cursor.previous);
                    let style = if current.is_some_and(|value| value.is_ascii_digit())
                        && !previous
                            .is_some_and(|value| identifier(value) && !value.is_ascii_digit())
                    {
                        OID
                    } else if current.is_some_and(identifier) {
                        IDENTIFIER
                    } else {
                        DEFAULT
                    };
                    self.set(style);
                    if current == Some(b'}') {
                        break;
                    }
                    self.advance(-1);
                }
            }
            Some(value) if value.is_ascii_digit() => {
                while self.cursor.more {
                    if !byte(self.cursor.current).is_some_and(|value| value.is_ascii_digit()) {
                        self.set(DEFAULT);
                        break;
                    }
                    self.set(OID);
                    self.advance(-1);
                }
            }
            Some(b':' | b'=' | b' ') => {}
            _ => self.begin_token(),
        }
    }
}

fn byte(value: i32) -> Option<u8> {
    u8::try_from(value).ok()
}

fn identifier(value: u8) -> bool {
    value == b'-' || value.is_ascii_alphanumeric()
}

/// # Safety
/// The caller supplies live Lexilla objects for the duration of this lex request.
unsafe fn notex_asn1_lex(
    native: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    let mut context = Context {
        native,
        cursor: unsafe { &mut *cursor },
        words,
    };
    while context.cursor.more {
        let current = byte(context.cursor.current);
        match context.cursor.state {
            DEFAULT => context.begin_token(),
            COMMENT if matches!(current, Some(b'\r' | b'\n')) => context.set(DEFAULT),
            IDENTIFIER if !current.is_some_and(identifier) => context.finish_identifier(),
            STRING if current == Some(b'"') => {
                context.advance(DEFAULT);
                context.begin_token();
            }
            SCALAR if !current.is_some_and(|value| value.is_ascii_digit()) => context.set(DEFAULT),
            OPERATOR => context.assignment(),
            _ => {}
        }
        context.advance(-1);
    }
}

fn lex_asn1(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    let styler: *mut Accessor = styler;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    unsafe { notex_asn1_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_asn1(_: usize, _: isize, _: i32, _: Keywords, _: &mut Accessor) {
    // The original ASN.1 lexer leaves all fold levels unchanged.
}

pub static MODULE: LexerModule = LexerModule {
    language: 63, // SCLEX_ASN1
    name: c"asn1",
    create: Create::Functions {
        lexer: lex_asn1,
        folder: Some(fold_asn1),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Keywords", c"Attributes", c"Descriptors", c"Types"]),
};
