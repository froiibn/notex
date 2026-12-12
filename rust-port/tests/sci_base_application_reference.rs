//! What the application of the editor oracle does with a `ScintillaBase`: completion
//! lists, user lists, call tips, the context menu, text from an input method and lexers.
//!
//! A step is one of these or one of the steps that the tests of the editor take, so lists
//! and tips also meet everything else. When it answers with messages, they come from
//! inside the notifications about lists too, and from inside a lexer.
//!
//! Not compared, because the original reads or writes memory that is not its own:
//! - another lexer set while a lexer is styling, which the original releases and then uses;
//! - the order in which carets at one place are typed at when there are more than 16, for
//!   which the original depends on `std::sort`;
//! - a list style that has no entry in the table of styles;
//! - a sorted list with a separator of NUL (see `auto_complete`), and null where a message
//!   needs text;
//! - ranges for `SCI_COLOURISE` outside the document with a lexer: the original lets the
//!   lexer loose there.

use std::ffi::CString;

use super::super::to_host;
use super::*;
use crate::lexlib::document::{Document, IDocument};
use crate::lexlib::lexer::{into_raw, Lexer};

/// The messages that `ScintillaBase::WndProc` handles, but for `SCI_SETILEXER` and
/// `SCI_REGISTERRGBAIMAGE`.
#[rustfmt::skip]
pub(super) const BASE_ROWS: &[Row] = rows![
    (AutoCShow, Entered, WordList), (AutoCCancel, Zero, Zero), (AutoCActive, Zero, Zero), (AutoCPosStart, Zero, Zero),
    (AutoCComplete, Zero, Zero), (AutoCSetSeparator, Separator, Zero), (AutoCGetSeparator, Zero, Zero), (AutoCStops, Zero, Characters),
    (AutoCSelect, Zero, Word), (AutoCGetCurrent, Zero, Zero), (AutoCGetCurrentText, Zero, Out), (AutoCSetCancelAtStart, Bool, Zero),
    (AutoCGetCancelAtStart, Zero, Zero), (AutoCSetFillUps, Zero, Characters), (AutoCSetChooseSingle, Bool, Zero),
    (AutoCGetChooseSingle, Zero, Zero), (AutoCSetIgnoreCase, Bool, Zero), (AutoCGetIgnoreCase, Zero, Zero),
    (AutoCSetCaseInsensitiveBehaviour, Int(0, 2), Zero), (AutoCGetCaseInsensitiveBehaviour, Zero, Zero), (AutoCSetMulti, Int(0, 2), Zero),
    (AutoCGetMulti, Zero, Zero), (AutoCSetOrder, Int(0, 2), Zero), (AutoCGetOrder, Zero, Zero), (UserListShow, Int(-1, 5), WordList),
    (AutoCSetAutoHide, Bool, Zero), (AutoCGetAutoHide, Zero, Zero), (AutoCSetOptions, Int(0, 3), Zero), (AutoCGetOptions, Zero, Zero),
    (AutoCSetDropRestOfWord, Bool, Zero), (AutoCGetDropRestOfWord, Zero, Zero), (AutoCSetMaxHeight, Int(1, 12), Zero),
    (AutoCGetMaxHeight, Zero, Zero), (AutoCSetMaxWidth, Int(0, 30), Zero), (AutoCGetMaxWidth, Zero, Zero), (AutoCSetStyle, Int(0, 39), Zero),
    (AutoCGetStyle, Zero, Zero), (AutoCSetImageScale, Int(0, 400), Zero), (AutoCGetImageScale, Zero, Zero), (RegisterImage, Int(0, 5), Pixmap),
    (ClearRegisteredImages, Zero, Zero), (AutoCSetTypeSeparator, TypeSeparator, Zero), (AutoCGetTypeSeparator, Zero, Zero),
    (CallTipShow, Position, Tip), (CallTipCancel, Zero, Zero), (CallTipActive, Zero, Zero), (CallTipPosStart, Zero, Zero),
    (CallTipSetPosStart, Position, Zero), (CallTipSetHlt, Int(0, 12), Int(0, 12)), (CallTipSetBack, Colour, Zero), (CallTipSetFore, Colour, Zero),
    (CallTipSetForeHlt, Colour, Zero), (CallTipUseStyle, Int(0, 60), Zero), (CallTipSetPosition, Bool, Zero), (UsePopUp, Int(0, 3), Zero),
    (GetLexer, Zero, Zero), (Colourise, Position, StyleEnd), (SetProperty, PropertyKey, PropertyValue), (GetProperty, PropertyKey, Out),
    (GetPropertyExpanded, PropertyKey, Out), (GetPropertyInt, PropertyKey, Int(-5, 50)), (SetKeyWords, Int(-1, 9), Characters),
    (GetLexerLanguage, Zero, Out), (PrivateLexerCall, Int(0, 9), Int(0, 99)), (PropertyNames, Zero, Out), (PropertyType, PropertyKey, Zero),
    (DescribeProperty, PropertyKey, Out), (DescribeKeyWordSets, Zero, Out), (GetLineEndTypesSupported, Zero, Zero),
    (AllocateSubStyles, Int(0, 20), Int(0, 5)), (GetSubStylesStart, Int(0, 20), Zero), (GetSubStylesLength, Int(0, 20), Zero),
    (GetStyleFromSubStyle, Int(0, 140), Zero), (GetPrimaryStyleFromStyle, Int(0, 200), Zero), (FreeSubStyles, Zero, Zero),
    (SetIdentifiers, Int(120, 140), Characters), (DistanceToSecondaryStyles, Zero, Zero), (GetSubStyleBases, Zero, Out),
    (GetNamedStyles, Zero, Zero), (NameOfStyle, Int(-1, 40), Out), (TagsOfStyle, Int(-1, 40), Out), (DescriptionOfStyle, Int(-1, 40), Out),
];

/// The messages of `ScintillaBase` that may insert text.
pub(super) const COMPLETING: &[Message] = &[Message::AutoCShow, Message::AutoCComplete];

/// The notifications that have the text of an item.
pub(super) const LIST_NOTIFICATIONS: &[Notification] = &[
    Notification::AutoCSelection,
    Notification::AutoCSelectionChange,
    Notification::AutoCCompleted,
    Notification::UserListSelection,
];

const LIST_SETTINGS: &[Message] = &[
    Message::AutoCSetSeparator,
    Message::AutoCStops,
    Message::AutoCSetCancelAtStart,
    Message::AutoCSetFillUps,
    Message::AutoCSetFillUps,
    Message::AutoCSetChooseSingle,
    Message::AutoCSetIgnoreCase,
    Message::AutoCSetCaseInsensitiveBehaviour,
    Message::AutoCSetMulti,
    Message::AutoCSetMulti,
    Message::AutoCSetOrder,
    Message::AutoCSetAutoHide,
    Message::AutoCSetOptions,
    Message::AutoCSetDropRestOfWord,
    Message::AutoCSetMaxHeight,
    Message::AutoCSetMaxWidth,
    Message::AutoCSetStyle,
    Message::AutoCSetImageScale,
    Message::AutoCSetTypeSeparator,
    Message::UsePopUp,
];

const LEXER_MESSAGES: &[Message] = &[
    Message::SetProperty,
    Message::SetProperty,
    Message::SetKeyWords,
    Message::SetKeyWords,
    Message::Colourise,
    Message::Colourise,
    Message::GetProperty,
    Message::GetPropertyInt,
    Message::AllocateSubStyles,
    Message::SetIdentifiers,
    Message::FreeSubStyles,
    Message::PrivateLexerCall,
    Message::NameOfStyle,
    Message::GetLineEndTypesSupported,
];

/// Keys that a list takes for itself.
const LIST_KEYS: &[Message] = &[
    Message::LineDown,
    Message::LineDown,
    Message::LineUp,
    Message::PageDown,
    Message::PageUp,
    Message::VCHome,
    Message::LineEnd,
    Message::DeleteBack,
    Message::DeleteBack,
    Message::DeleteBackNotLine,
    Message::Tab,
    Message::NewLine,
];

/// Keys that a call tip survives, and some that it does not.
const TIP_KEYS: &[Message] = &[
    Message::CharLeft,
    Message::CharLeftExtend,
    Message::CharRight,
    Message::CharRightExtend,
    Message::EditToggleOvertype,
    Message::DeleteBack,
    Message::DeleteBackNotLine,
    Message::LineUp,
    Message::Cancel,
];

impl Config {
    pub(super) fn base(seed: u64, plan: Plan, reentrant: bool) -> Self {
        let mut rng = Rng::new(seed ^ 0x2545_f491);
        Self { popups: true, code_page: [65001, 65001, 65001, 0, 932, 949, 936, 950, 1361][rng.below(9)], ..Self::new(seed, plan, reentrant) }
    }
}

impl Application {
    pub(super) fn base_value(&self, editor: usize, kind: Kind) -> i64 {
        match kind {
            Entered => self.pick(&[0, 0, 0, 1, 1, 2, 3, 7, 60]),
            // NUL only where nothing is sorted
            Separator => {
                if self.ask(editor, Message::AutoCGetOrder) == 0 && self.chance(6) {
                    0
                } else {
                    self.pick(&[b' ', b' ', b'\n', b'|', b',', b'\xe9']).into()
                }
            }
            TypeSeparator => self.pick(&[b'?', b'?', b'#', b'\0', b'\xff']).into(),
            StyleEnd => if self.chance(50) { -1 } else { self.position(editor, false) },
            _ => 0,
        }
    }

    pub(super) fn base_text(&self, editor: usize, kind: Kind) -> Option<Vec<u8>> {
        Some(match kind {
            WordList => self.word_list(editor),
            Word => self.word(),
            Characters => self.pick(&[b"" as &[u8], b"(", b" ", b".;", b"ab", b"()[]{};., ", b"int return Word", b"\xe9\xb0"]).to_vec(),
            Tip => {
                let mut tip = self.pick(&[b"f(int a, int b)" as &[u8], b"\x01 2 of 3 \x02 f(x)", b"one\ntwo lines\n\n", b"tab\tand\ttab", b"", b"W"]).to_vec();
                if self.chance(40) {
                    tip.extend(self.text(3).into_iter().filter(|&byte| byte != 0));
                }
                tip
            }
            PropertyKey => self.pick(&[b"fold" as &[u8], b"fold.compact", b"lexer.cpp.track.preprocessor", b"tab.timmy.whinge.level", b"other", b""]).to_vec(),
            PropertyValue => self.pick(&[b"1" as &[u8], b"0", b"", b" 12x", b"-3", b"99999999999", b"text"]).to_vec(),
            _ => return None,
        })
    }

    /// A word for lists, which often starts as a word of the text does.
    fn word(&self) -> Vec<u8> {
        let mut word = self.pick(&[b"a" as &[u8], b"aWordPart", b"A", b"ab", b"Word", b"word", b"WORD", b"Words", b"xyz", b"x", b"two", b"HTMLParser", b"b", b"12", b"int", b"_"]).to_vec();
        if self.chance(25) {
            word.extend(self.text(1).into_iter().filter(|byte| !matches!(byte, 0..=b' ' | b'?' | b'#' | b'|' | b',')));
        }
        word
    }

    /// Words with the separator there is now, and perhaps numbers of images. At most 16, as
    /// `std::sort` mixes the same words in longer lists.
    fn word_list(&self, editor: usize) -> Vec<u8> {
        let separator = self.ask(editor, Message::AutoCGetSeparator) as u8;
        let type_separator = self.ask(editor, Message::AutoCGetTypeSeparator) as u8;
        let count = self.pick(&[0, 1, 1, 1, 2, 3, 5, 9, 14]);
        let mut list = Vec::new();
        for i in 0..count {
            if i > 0 {
                list.push(if separator == 0 { b' ' } else { separator });
            }
            list.extend(self.word().into_iter().filter(|&byte| byte != separator));
            if type_separator != 0 && self.chance(25) {
                list.push(type_separator);
                list.extend_from_slice(self.pick(&[b"1" as &[u8], b"3", b"77", b""]));
            }
        }
        list
    }

    /// Whether the original survives a message of `ScintillaBase`.
    pub(super) fn base_allowed(&self, editor: usize, message: Message) -> bool {
        if COMPLETING.contains(&message) {
            self.settle(editor);
        }
        message != Message::AutoCSetOrder || self.ask(editor, Message::AutoCGetSeparator) != 0
    }

    /// Whether a message changes the text or the selection, or styles the text.
    pub(super) fn base_disturbs(message: Message) -> bool {
        COMPLETING.contains(&message) || message == Message::Colourise
    }

    pub(super) fn base_row(message: Message) -> &'static Row {
        BASE_ROWS.iter().find(|row| row.message == message).unwrap_or_else(|| panic!("no row for message {}", message.0))
    }

    fn send_base(&self, editor: usize, messages: &[Message]) {
        self.send_row(editor, Self::base_row(self.pick(messages)));
    }

    pub(super) fn base_start(&self) {
        for editor in 0..if self.config.second_view { 2 } else { 1 } {
            if self.chance(50) {
                self.set_lexer(editor);
            }
            if self.config.plan == Plan::Work {
                for _ in 0..self.below(12) {
                    self.send_base(editor, LIST_SETTINGS);
                }
            }
        }
    }

    pub(super) fn base_step(&self) {
        self.budget.set(12);
        self.padding.set(false);
        let editor = if self.config.second_view && self.chance(25) { 1 } else { 0 };
        let none = [0.0; 4];
        if self.config.plan == Plan::Messages && self.chance(50) {
            self.send_row(editor, &BASE_ROWS[self.below(BASE_ROWS.len())]);
            return;
        }
        match self.below(100) {
            0..22 => self.list_session(editor),
            22..32 => self.tip_session(editor),
            32..38 => self.send_base(editor, LIST_SETTINGS),
            38..46 => self.send_base(editor, LEXER_MESSAGES),
            46..48 => self.set_lexer(editor),
            48..51 => {
                // With something to do again, and sometimes no way to do it
                if self.chance(30) && self.allowed(editor, Message::Undo) {
                    self.send(editor, Message::Undo, 0, 0);
                }
                let read_only = self.ask(editor, Message::GetReadOnly);
                if self.chance(30) {
                    self.send(editor, Message::SetReadOnly, 1, 0);
                }
                let at = [self.range(0, 299) as f64, self.range(0, 199) as f64, 0.0, 0.0];
                self.operate(editor, Op::ContextMenu, [0; 4], at, &[]);
                self.send(editor, Message::SetReadOnly, read_only as usize, 0);
            }
            51..54 => {
                let command = self.range(0, 18);
                // Paste, and delete, which takes the styles of a rectangle
                if (command == 14 && !self.allowed(editor, Message::Paste)) || !self.allowed(editor, Message::Clear) {
                    return;
                }
                self.padding.set(command == 14);
                self.operate(editor, Op::MenuCommand, [command, 0, 0, 0], none, &[]);
            }
            54..57 => self.input_method(editor),
            57..59 => self.image(editor),
            59..61 => {
                let monitor = self.pick(&[[0.0, 0.0, 300.0, 200.0], [0.0, 0.0, 1920.0, 1080.0], [0.0, 0.0, 1920.0, 0.0], [-50.0, 20.0, 150.0, 120.5], [0.0, -900.0, 800.0, 60.0]]);
                self.operate(editor, Op::Surroundings, [self.range(0, 1), self.range(-20, 40), self.range(-20, 40), 0], monitor, &[]);
            }
            _ => self.step(),
        }
    }

    /// Shows a list and perhaps goes on as a user does: types, moves, clicks.
    fn list_session(&self, editor: usize) {
        if self.chance(30) {
            self.type_character(editor);
        }
        if self.ask(editor, Message::AutoCActive) == 0 || self.chance(15) {
            self.send_row(editor, Self::base_row(self.pick(&[Message::AutoCShow, Message::AutoCShow, Message::AutoCShow, Message::UserListShow])));
        }
        for _ in 0..self.below(6) {
            match self.below(20) {
                0..8 => self.type_character(editor),
                8..14 => self.press(editor, LIST_KEYS),
                14 => self.press(editor, COMMANDS),
                15 => {
                    self.operate(editor, Op::ListSelect, [self.range(-1, 14), 0, 0, 0], [0.0; 4], &[]);
                }
                16 => {
                    self.settle(editor);
                    self.operate(editor, Op::ListDoubleClick, [0; 4], [0.0; 4], &[]);
                }
                17 => self.send_base(editor, &[Message::AutoCSelect, Message::AutoCGetCurrentText, Message::AutoCGetCurrent, Message::AutoCComplete]),
                18 => self.paint(editor),
                _ => self.act(editor),
            }
        }
    }

    fn tip_session(&self, editor: usize) {
        if self.ask(editor, Message::CallTipActive) == 0 || self.chance(40) {
            self.send_base(editor, &[Message::CallTipShow]);
        }
        for _ in 0..self.below(4) {
            match self.below(10) {
                0..3 => self.press(editor, TIP_KEYS),
                3 => self.send_base(editor, &[Message::CallTipSetHlt, Message::CallTipUseStyle, Message::CallTipSetPosition, Message::CallTipSetPosStart, Message::CallTipSetFore]),
                4..6 => {
                    let at = [self.range(0, 60) as f64, self.range(0, 30) as f64, 0.0, 0.0];
                    self.operate(editor, Op::CallTipClick, [0; 4], at, &[]);
                }
                6..9 => {
                    self.operate(editor, Op::PaintCallTip, [0; 4], [0.0; 4], &[]);
                }
                _ => self.type_character(editor),
            }
        }
    }

    fn press(&self, editor: usize, messages: &[Message]) {
        let message = self.pick(messages);
        if self.allowed(editor, message) {
            self.operate(editor, Op::KeyCommand, [message.0.into(), 0, 0, 0], [0.0; 4], &[]);
        }
    }

    /// A character that often continues a word, fills it up or stops the list.
    fn type_character(&self, editor: usize) {
        let text: &[u8] = self.pick(&[b"a" as &[u8], b"a", b"W", b"w", b"o", b"x", b"b", b"(", b" ", b";", b".", b"1", b"\t"]);
        let text = match self.config.code_page {
            65001 if self.chance(10) => "é".as_bytes(),
            932 | 936 | 949 | 950 | 1361 if self.chance(10) => b"\xb0\xa1",
            _ => text,
        };
        // Completing at many carets may leave several at one place, and then the list's
        // fill-up is typed at them in the order that `std::sort` gives
        let fills_many = self.ask(editor, Message::AutoCActive) != 0 && self.ask(editor, Message::AutoCGetMulti) != 0 && self.ask(editor, Message::GetSelections) > 16;
        if self.sorts_alike(editor) && !fills_many {
            self.settle(editor);
            self.operate(editor, Op::Character, [self.pick(&[0, 0, 0, 2]), 0, 0, 0], [0.0; 4], text);
        }
    }

    /// As `ScintillaWin` does with composed text: indicators below it and carets moved, but
    /// never outside the document.
    fn input_method(&self, editor: usize) {
        let carets: Vec<i64> = (0..self.ask(editor, Message::GetSelections)).map(|n| self.side.send(editor, Message::GetSelectionNStart, n as usize, 0) as i64).collect();
        let (first, last) = (carets.iter().min().copied().unwrap_or(0), carets.iter().max().copied().unwrap_or(0));
        if self.chance(50) {
            let length = self.range(0, 4).min(first);
            self.operate(editor, Op::ImeIndicator, [self.pick(&[7, 8, 32, 33, 34, 35, 43, 44]), length, 0, 0], [0.0; 4], &[]);
        } else {
            let offset = self.range(-4, 4).clamp(-first, (self.ask(editor, Message::GetLength) - last).max(-first));
            self.operate(editor, Op::MoveImeCarets, [offset, 0, 0, 0], [0.0; 4], &[]);
        }
    }

    fn image(&self, editor: usize) {
        let (width, height) = (self.range(0, 9) as usize, self.range(1, 9) as usize);
        let mut keep = Keep::default();
        self.note(format!("[{editor}] RegisterRGBAImage {width}x{height}"));
        self.send(editor, Message::RGBAImageSetWidth, width, 0);
        self.send(editor, Message::RGBAImageSetHeight, height, 0);
        let pixels = keep.bytes(&(0..width * height * 4).map(|byte| byte as u8).collect::<Vec<_>>());
        self.send(editor, Message::RegisterRGBAImage, self.below(5), pixels);
    }

    /// Gives the document a lexer that logs, one of NoteX, or none.
    pub(super) fn set_lexer(&self, editor: usize) {
        let what = self.below(10);
        self.note(format!("[{editor}] SetILexer({what})"));
        let lexer = match what {
            0..5 => into_raw(Box::new(RecordingLexer::new(self))),
            5..7 => crate::lexlib::registry::find("lmCPP").expect("the C++ lexer").create(),
            7 => crate::lexlib::registry::find("lmPython").expect("the Python lexer").create(),
            _ => ptr::null_mut(),
        };
        self.send(editor, Message::SetILexer, 0, lexer as isize);
    }

    /// The lexer is styling, and may send messages as a plugin could.
    fn lexing(&self) {
        self.styling.set(self.styling.get() + 1);
        self.send_back(0, Call::Lexer, 0);
        self.styling.set(self.styling.get() - 1);
    }
}

// ---------------------------------------------------------------- a lexer

/// A lexer that logs every call, and answers so that each function is told apart.
struct RecordingLexer {
    identifier: i32,
    line_ends: i32,
    properties: BTreeMap<Vec<u8>, CString>,
    sub_styles: i32,
    /// The last text it returned.
    text: CString,
}

impl RecordingLexer {
    fn new(application: &Application) -> Self {
        Self {
            identifier: application.range(1, 2000) as i32,
            line_ends: application.pick(&[0, 1, 1, 2, 3]),
            properties: BTreeMap::new(),
            sub_styles: 0,
            text: CString::default(),
        }
    }

    fn log(function: i64, ints: &[i64], text: &[u8]) {
        to_host(0, Call::Lexer, &[&[function], ints].concat(), text, None);
    }

    fn answer(&mut self, text: String) -> *const c_char {
        self.text = CString::new(text).unwrap_or_default();
        self.text.as_ptr()
    }

    /// Text for some styles, nothing for others.
    fn about_style(&mut self, what: &str, style: i32) -> *const c_char {
        match style {
            ..0 => ptr::null(),
            0..20 => self.answer(format!("{what} {style} of {}", self.identifier)),
            _ => c"".as_ptr(),
        }
    }
}

impl Drop for RecordingLexer {
    fn drop(&mut self) {
        Self::log(1, &[self.identifier.into()], b"");
    }
}

impl Lexer for RecordingLexer {
    fn property_names(&mut self) -> *const c_char {
        Self::log(2, &[], b"");
        c"fold\nother".as_ptr()
    }
    fn property_type(&mut self, name: &[u8]) -> i32 {
        Self::log(3, &[], name);
        name.len() as i32 % 3
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        Self::log(4, &[], name);
        if name.is_empty() { ptr::null() } else { self.answer(format!("about {}", String::from_utf8_lossy(name))) }
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> isize {
        Self::log(5, &[], &[key, b"=", value].concat());
        self.properties.insert(key.to_vec(), CString::new(value).unwrap_or_default());
        [-1, 0, 5][(key.len() + value.len()) % 3]
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        Self::log(6, &[], key);
        self.properties.get(key).map_or(ptr::null(), |value| value.as_ptr())
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        Self::log(7, &[], b"");
        c"Keywords\nTypes".as_ptr()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> isize {
        Self::log(8, &[n.into()], list);
        [-1, 0, 3][list.len() % 3]
    }
    fn lex(&mut self, start: usize, length: isize, init_style: i32, document: *mut IDocument) {
        Self::log(9, &[start as i64, length as i64, init_style.into()], b"");
        let Some(application) = APPLICATION.with(|application| application.borrow().clone()) else {
            return;
        };
        let document = Document(document);
        document.start_styling(start as isize);
        let mut position = start as isize;
        let end = position + length;
        while position < end {
            let run = (1 + position * 5 % 11).min(end - position);
            document.set_style_for(run, (position / 4 % 8) as u8);
            position += run;
            if position % 5 == 0 {
                application.lexing();
            }
        }
    }
    fn fold(&mut self, start: usize, length: isize, init_style: i32, document: *mut IDocument) {
        Self::log(10, &[start as i64, length as i64, init_style.into()], b"");
        let document = Document(document);
        let last = document.line_from_position(start as isize + length);
        for line in document.line_from_position(start as isize)..=last {
            let depth = (line % 3) as i32;
            document.set_level(line, 0x400 + depth + if depth < 2 { 0x2000 } else { 0 });
            document.set_line_state(line, depth);
        }
    }
    fn private_call(&mut self, operation: i32, pointer: *mut c_void) -> *mut c_void {
        Self::log(11, &[operation.into(), pointer as i64], b"");
        (operation as usize * 1000 + pointer as usize) as *mut c_void
    }
    fn line_end_types_supported(&mut self) -> i32 {
        Self::log(12, &[], b"");
        self.line_ends
    }
    fn allocate_sub_styles(&mut self, style_base: i32, number_styles: i32) -> i32 {
        Self::log(13, &[style_base.into(), number_styles.into()], b"");
        self.sub_styles += number_styles;
        128 + self.sub_styles
    }
    fn sub_styles_start(&mut self, style_base: i32) -> i32 {
        Self::log(14, &[style_base.into()], b"");
        128 + style_base
    }
    fn sub_styles_length(&mut self, style_base: i32) -> i32 {
        Self::log(15, &[style_base.into()], b"");
        style_base + self.sub_styles
    }
    fn style_from_sub_style(&mut self, sub_style: i32) -> i32 {
        Self::log(16, &[sub_style.into()], b"");
        sub_style - 100
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        Self::log(17, &[style.into()], b"");
        style % 64
    }
    fn free_sub_styles(&mut self) {
        Self::log(18, &[], b"");
        self.sub_styles = 0;
    }
    fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>) {
        Self::log(19, &[style.into(), identifiers.is_some().into()], identifiers.unwrap_or_default());
    }
    fn distance_to_secondary_styles(&mut self) -> i32 {
        Self::log(20, &[], b"");
        64
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        Self::log(21, &[], b"");
        c"\x0b\x11".as_ptr()
    }
    fn named_styles(&mut self) -> i32 {
        Self::log(22, &[], b"");
        25
    }
    fn name_of_style(&mut self, style: i32) -> *const c_char {
        Self::log(23, &[style.into()], b"");
        self.about_style("name", style)
    }
    fn tags_of_style(&mut self, style: i32) -> *const c_char {
        Self::log(24, &[style.into()], b"");
        self.about_style("tags", style)
    }
    fn description_of_style(&mut self, style: i32) -> *const c_char {
        Self::log(25, &[style.into()], b"");
        self.about_style("description", style)
    }
    fn get_name(&mut self) -> *const c_char {
        Self::log(26, &[], b"");
        c"recording".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        Self::log(27, &[], b"");
        self.identifier
    }
}

// ---------------------------------------------------------------- tests

fn compare_base(plan: Plan, reentrant: bool, scenarios: u64, steps: usize) -> Totals {
    compare_configs(&|seed| Config::base(seed, plan, reentrant), scenarios, steps)
}

/// Scenarios whose steps are messages of any kind. Every message of `ScintillaBase` is
/// sent.
#[test]
fn base_messages_match_original() {
    let totals = compare_base(Plan::Messages, false, 500, 250);
    totals.report("base messages");
    if environment("NOTEX_EDITOR_SEED").is_none() && environment("NOTEX_EDITOR_SCENARIOS").is_none() {
        let special = [Message::SetILexer, Message::RegisterRGBAImage];
        let count = |message: Message| totals.sent.get(&message.0).copied().unwrap_or(0);
        let missing: Vec<i32> = BASE_ROWS.iter().map(|row| row.message).chain(special).filter(|&message| count(message) == 0).map(|message| message.0).collect();
        assert!(missing.is_empty(), "never sent: {missing:?}");
        let least = BASE_ROWS.iter().min_by_key(|row| count(row.message)).map(|row| (row.name, count(row.message)));
        println!("{} messages of ScintillaBase, the rarest {least:?} times", BASE_ROWS.len() + special.len());
    }
}

/// Scenarios that type with lists and tips, edit, click and paint with many settings.
#[test]
fn base_work_matches_original() {
    let totals = compare_base(Plan::Work, false, 1000, 200);
    totals.report("base work");
    if environment("NOTEX_EDITOR_SEED").is_none() && environment("NOTEX_EDITOR_SCENARIOS").is_none() {
        let others = [Notification::AutoCCancelled, Notification::AutoCCharDeleted, Notification::CallTipClick];
        for notification in LIST_NOTIFICATIONS.iter().chain(&others) {
            assert!(totals.called.contains_key(&(Call::NotifyParent, notification.0)), "never notified: {}", notification.0);
        }
    }
}

/// The same with an application that sends messages from inside the editor's calls.
#[test]
fn base_answered_with_messages_matches_original() {
    compare_base(Plan::Work, true, 1200, 150).report("base answered");
}

/// Every number a message can have, without parameters, so also those that are none.
#[test]
fn every_message_number_without_parameters_matches_original_base() {
    /// The original reads the text they point to without a check.
    const NEED_PARAMETERS: &[Message] = &[
        Message::AutoCStops,
        Message::AutoCSelect,
        Message::AutoCSetFillUps,
        Message::CallTipShow,
        Message::RegisterImage,
    ];
    compare_numbers(&|seed| Config::base(seed, Plan::Work, false), NEED_PARAMETERS);
}
