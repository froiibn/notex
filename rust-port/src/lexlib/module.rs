//! Lexilla's `LexerModule`, `LexerBase` and `LexerSimple`: lexers written as a
//! colouring function and an optional folding function.
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::{
    accessor::{Accessor, PropSet},
    document::{IDocument, Position},
    lexer::{KEYWORDSET_MAX, Lexer, LexicalClass, into_raw},
    option_set::join_word_list_descriptions,
    word_list::WordList,
};
use std::ffi::{CStr, CString, c_char, c_void};

/// The keyword lists a function lexer receives, indexed by `WordListSet` slot.
pub type Keywords<'a> = &'a [&'a WordList];

pub type LexerFunction =
    fn(start: usize, length: Position, init_style: i32, keywords: Keywords, styler: &mut Accessor);
pub type LexerFactory = unsafe extern "C" fn() -> *mut c_void;

/// How a catalogue entry creates its lexer.
pub enum Create {
    /// A colouring function and an optional folding function (`LexerSimple`).
    Functions {
        lexer: LexerFunction,
        folder: Option<LexerFunction>,
        classes: &'static [LexicalClass],
    },
    /// A lexer object factory.
    Factory(LexerFactory),
}

pub struct LexerModule {
    pub language: i32,
    pub name: &'static CStr,
    pub create: Create,
    pub word_list_descriptions: Option<&'static [&'static CStr]>,
}

impl LexerModule {
    /// `GetNumWordLists`: -1 when the module declares no descriptions.
    pub fn num_word_lists(&self) -> i32 {
        self.word_list_descriptions
            .map_or(-1, |descriptions| descriptions.len() as i32)
    }
    pub fn factory(&self) -> Option<LexerFactory> {
        match self.create {
            Create::Factory(factory) => Some(factory),
            Create::Functions { .. } => None,
        }
    }
    /// `Create`: a new `ILexer5 *` owned by the caller.
    pub fn create(&'static self) -> *mut c_void {
        match self.create {
            Create::Factory(factory) => unsafe { factory() },
            Create::Functions { .. } => into_raw(Box::new(LexerSimple::new(self))),
        }
    }
    fn lex(&self, start: usize, length: Position, init_style: i32, keywords: Keywords, styler: &mut Accessor) {
        if let Create::Functions { lexer, .. } = self.create {
            lexer(start, length, init_style, keywords, styler);
        }
    }
    fn fold(
        &self,
        mut start: usize,
        mut length: Position,
        mut init_style: i32,
        keywords: Keywords,
        styler: &mut Accessor,
    ) {
        let Create::Functions { folder: Some(folder), .. } = self.create else {
            return;
        };
        let mut line = styler.get_line(start as Position);
        if line > 0 {
            line -= 1;
            let new_start = styler.line_start(line);
            length = length.wrapping_add((start as Position).wrapping_sub(new_start));
            start = new_start as usize;
            init_style = 0;
            if start > 0 {
                init_style = styler.style_index_at(start as Position - 1);
            }
        }
        folder(start, length, init_style, keywords, styler);
    }
}

const NUM_WORD_LISTS: usize = KEYWORDSET_MAX + 1;

/// `LexerSimple` over `LexerBase`.
pub struct LexerSimple {
    module: &'static LexerModule,
    props: PropSet,
    keywords: [WordList; NUM_WORD_LISTS],
    word_lists: CString,
}

impl LexerSimple {
    pub fn new(module: &'static LexerModule) -> Self {
        let descriptions = module.word_list_descriptions.unwrap_or(&[]);
        Self {
            module,
            props: PropSet::default(),
            keywords: std::array::from_fn(|_| WordList::default()),
            word_lists: join_word_list_descriptions(descriptions),
        }
    }
    fn classes(&self) -> &'static [LexicalClass] {
        match self.module.create {
            Create::Functions { classes, .. } => classes,
            Create::Factory(_) => &[],
        }
    }
}

impl Lexer for LexerSimple {
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        if self.props.set(key, value) { 0 } else { -1 }
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.props.get_terminated(key)
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.word_lists.as_ptr()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let changed = usize::try_from(n)
            .ok()
            .and_then(|n| self.keywords.get_mut(n))
            .is_some_and(|words| words.set(list, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, &self.props) };
        let keywords: [&WordList; NUM_WORD_LISTS] = std::array::from_fn(|n| &self.keywords[n]);
        self.module.lex(start, length, init_style, &keywords, &mut styler);
        styler.flush();
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        if self.props.get_int(b"fold", 0) != 0 {
            let mut styler = unsafe { Accessor::new(document, &self.props) };
            let keywords: [&WordList; NUM_WORD_LISTS] = std::array::from_fn(|n| &self.keywords[n]);
            self.module.fold(start, length, init_style, &keywords, &mut styler);
            styler.flush();
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        self.classes()
    }
    fn get_name(&mut self) -> *const c_char {
        self.module.name.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        self.module.language
    }
}

/// The keyword lists as the native adapters passed them: `WordList *words[]`.
pub fn words_pointer(keywords: Keywords) -> *const c_void {
    keywords.as_ptr().cast()
}

/// Validates a lexing range as Lexilla's adapters do before styling.
pub fn valid_range(start: usize, length: Position, size: Position) -> bool {
    let size = size as usize;
    start <= size && length >= 0 && (length as usize) <= size - start
}
