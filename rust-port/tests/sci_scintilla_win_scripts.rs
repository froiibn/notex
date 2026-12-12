//! The scripts of `sci_scintilla_win_oracle_reference.rs`: random operations by theme, and
//! a few written by hand for what chance seldom meets.

use windows_sys::Win32::System::Com::{DATADIR_GET, DATADIR_SET};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::UI::Controls::{EM_LINEFROMCHAR, EM_REPLACESEL, EM_SETSEL, WM_MOUSELEAVE};
use windows_sys::Win32::UI::Input::Ime::{
    ATTR_CONVERTED, ATTR_INPUT, ATTR_TARGET_CONVERTED, ATTR_TARGET_NOTCONVERTED, CS_NOMOVECARET, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR,
    IMR_DOCUMENTFEED, IMR_RECONVERTSTRING,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use super::*;
use crate::sci::document::regex::exception_message;
use crate::sci::document::{document_option, find_option, Document, RustRegexSearch};
use crate::sci::scintilla_base::ScintillaBaseHost;
use crate::sci::win32::scintilla_win::ScintillaWin;

const UTF8: u32 = 65001;
/// The code pages of documents; 0 is for a single byte each.
const CODE_PAGES: [u32; 7] = [UTF8, 0, 949, 932, 936, 950, 1361];
/// Windows, Default, Symbol, Baltic, Russian, Greek, Turkish, East Europe, Thai, Vietnamese
/// and Korean.
const CHARACTER_SETS: [isize; 11] = [0, 1, 2, 186, 204, 161, 162, 238, 222, 163, 129];

const WORDS: [&str; 22] = [
    "one", "Two three", " ", "\t", "\r\n", "\n", "long identifier_with_underscores", "()", "{[x]}", "éÈß", "ΣΛάνδρος", "Привет", "한글 漢字",
    "漢", "字한", "日本語テキスト", "中文", "İı", "😀", "a𝒳b", "ﬁ", "0123456789",
];

const XPM: &str = "/* XPM */\nstatic char *x[] = {\n/* */\n\"3 2 2 1\",\n\"  c None\",\n\". c #FF0000\",\n\". .\",\n\" . \"};\n";

/// Text in a code page. What it does not have becomes a question mark.
pub(super) fn encode(code_page: u32, text: &str) -> Vec<u8> {
    if code_page == UTF8 {
        return text.as_bytes().to_vec();
    }
    let code_page = if code_page == 0 { 1252 } else { code_page };
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut bytes = vec![0u8; wide.len() * 4];
    let length = unsafe { WideCharToMultiByte(code_page, 0, wide.as_ptr(), wide.len() as i32, bytes.as_mut_ptr(), bytes.len() as i32, ptr::null(), ptr::null_mut()) };
    bytes.truncate(length as usize);
    bytes
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

const fn send(message: Message, w_param: usize, l_param: isize) -> Op {
    Op::Send(message.0 as u32, w_param, l_param)
}

fn text(message: Message, w_param: usize, text: impl Into<Vec<u8>>) -> Op {
    Op::Text(message.0 as u32, w_param, text.into())
}

fn change(what: &'static str, change: impl Fn(&Session) + 'static) -> Op {
    Op::Session(what, Rc::new(change))
}

/// Make a call fail once, or give another result.
fn answer(call: &'static str, result: i64) -> Op {
    change(call, move |session| session.answers.borrow_mut().push((call, result)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Theme {
    Keys,
    Mouse,
    Input,
    Clipboard,
    Edit,
    Window,
    Direct2D,
    Popups,
    Drag,
    Everything,
}

struct Generator {
    rng: Rng,
    code_page: u32,
    /// Whether lines are wrapped. The original then inserts spaces for ever when it pastes
    /// a rectangle to the right of where lines end.
    wraps: bool,
    ops: Vec<Op>,
}

impl Generator {
    fn new(seed: u64, theme: Theme) -> Self {
        let mut rng = Rng::new(seed);
        let code_page = CODE_PAGES[if rng.chance(45) { 0 } else { rng.below(CODE_PAGES.len()) }];
        let wraps = rng.chance(30) && !matches!(theme, Theme::Clipboard | Theme::Drag);
        Self { rng, code_page, wraps, ops: Vec::new() }
    }

    fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn words(&mut self, most: usize) -> String {
        (0..self.rng.below(most + 1)).map(|_| self.pick(&WORDS)).collect()
    }

    fn document_text(&mut self, most: usize) -> Vec<u8> {
        let words = self.words(most);
        encode(self.code_page, &words)
    }

    fn position(&mut self) -> isize {
        if self.rng.chance(10) { -1 } else { self.rng.range(0, 90) as isize }
    }

    fn point(&mut self) -> (i32, i32) {
        if self.rng.chance(12) {
            (self.rng.range(-30, 400) as i32, self.rng.range(-30, 260) as i32)
        } else {
            (self.rng.range(0, 290) as i32, self.rng.range(0, 110) as i32)
        }
    }

    fn modifiers(&mut self) -> Vec<i32> {
        [VK_SHIFT, VK_CONTROL, VK_MENU].into_iter().filter(|_| self.rng.chance(20)).map(i32::from).collect()
    }

    /// A document with the settings that decide how the window behaves.
    fn set_up(&mut self) {
        let code_page = self.code_page;
        self.push(send(Message::SetCodePage, code_page as usize, 0));
        if code_page == 0 || self.rng.chance(15) {
            let character_set = self.pick(&CHARACTER_SETS);
            self.push(send(Message::StyleSetCharacterSet, 32, character_set));
        }
        if self.rng.chance(25) {
            let font = self.pick(&["Malgun Gothic", "맑은 고딕", "a font name of thirty characters", "x"]);
            self.push(text(Message::StyleSetFont, 32, font));
            let size = self.rng.range(1, 24) as isize;
            self.push(send(Message::StyleSetSize, 32, size));
            self.push(send(Message::StyleSetItalic, 32, 1));
            self.push(send(Message::StyleClearAll, 0, 0));
        }
        let document = self.document_text(40);
        self.push(text(Message::SetText, 0, document));
        for (message, percent, most) in [
            (Message::SetMultipleSelection, 50, 1),
            (Message::SetAdditionalSelectionTyping, 50, 1),
            (Message::SetMultiPaste, 30, 1),
            (Message::SetVirtualSpaceOptions, 35, 3),
            (Message::SetEOLMode, 30, 2),
            (Message::SetCommandEvents, 30, 1),
            (Message::SetMouseDwellTime, 50, 900),
            (Message::SetIdleStyling, 30, 3),
            (Message::SetCaretStyle, 20, 2),
            (Message::SetCaretWidth, 20, 4),
            (Message::SetMouseWheelCaptures, 30, 1),
            (Message::SetMouseDownCaptures, 20, 1),
            (Message::SetMouseSelectionRectangularSwitch, 30, 1),
            (Message::SetIMEInteraction, 60, 1),
            (Message::SetOvertype, 15, 1),
            (Message::SetReadOnly, 5, 1),
            (Message::SetBufferedDraw, 20, 1),
            (Message::SetHScrollBar, 20, 1),
            (Message::SetVScrollBar, 20, 1),
            (Message::SetEndAtLastLine, 30, 1),
            (Message::SetScrollWidth, 30, 900),
            (Message::SetScrollWidthTracking, 30, 1),
            (Message::StyleSetHotSpot, 0, 1),
        ] {
            if self.rng.chance(percent) {
                let value = self.rng.range(0, most) as usize;
                self.push(send(message, value, 0));
            }
        }
        if self.wraps {
            let mode = self.rng.below(4);
            self.push(send(Message::SetWrapMode, mode, 0));
        }
        if self.rng.chance(30) {
            self.push(send(Message::SetMarginWidthN, 0, 24));
            self.push(send(Message::SetMarginSensitiveN, 0, 1));
        }
        if self.rng.chance(25) {
            self.push(send(Message::StyleSetHotSpot, 1, 1));
            self.push(send(Message::StartStyling, 3, 0));
            self.push(send(Message::SetStyling, 6, 1));
        }
        if self.rng.chance(25) {
            self.push(change("the mouse vanishes", |session| session.mouse_vanishes.set(true)));
            self.push(Op::Send(WM_SETTINGCHANGE, 0, 0));
        }
        if self.rng.chance(60) {
            self.push(Op::Focus(true));
        }
        self.push(Op::Paint(None));
    }

    fn select(&mut self) {
        let (anchor, caret) = (self.position(), self.position());
        match self.rng.below(8) {
            0 => self.push(send(Message::SetEmptySelection, caret.max(0) as usize, 0)),
            1 => self.push(Op::Within(Message::AddSelection, caret.max(0), anchor.max(0))),
            2 => {
                self.push(Op::Within(Message::SetRectangularSelectionAnchor, anchor.max(0), 0));
                self.push(Op::Within(Message::SetRectangularSelectionCaret, caret.max(0), 0));
            }
            3 => self.push(send(Message::SelectAll, 0, 0)),
            4 => self.push(send(Message::GotoPos, caret.max(0) as usize, 0)),
            _ => self.push(send(Message::SetSel, anchor as usize, caret)),
        }
    }

    fn keys(&mut self) {
        let modifiers = self.modifiers();
        match self.rng.below(12) {
            0..=4 => {
                let key = self.pick(&[
                    VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_BACK, VK_DELETE, VK_RETURN, VK_TAB, VK_INSERT, VK_ESCAPE,
                    VK_ADD, VK_SUBTRACT, VK_DIVIDE, VK_OEM_2, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_3, VK_LWIN, VK_RWIN, VK_APPS, VK_CLEAR, b'A'.into(),
                    b'C'.into(), b'D'.into(), b'L'.into(), b'T'.into(), b'U'.into(), b'V'.into(), b'X'.into(), b'Y'.into(), b'Z'.into(), VK_F5,
                ]);
                let message = if self.rng.chance(15) { WM_SYSKEYDOWN } else { WM_KEYDOWN };
                let l_param = if self.rng.chance(50) { 1 << 24 | 1 } else { 1 };
                self.push(Op::Key { message, key: key.into(), l_param, modifiers });
                if self.rng.chance(30) {
                    self.push(Op::Key { message: WM_CHAR, key: 13, l_param: 1, modifiers: Vec::new() });
                }
            }
            5..=8 => {
                let word = self.pick(&WORDS);
                for unit in wide(word).into_iter().take(6) {
                    self.push(Op::Send(WM_CHAR, unit.into(), 1));
                }
                if self.rng.chance(10) {
                    // Half a character
                    let unit = self.pick(&[0xD83D, 0xDE00]);
                    self.push(Op::Send(WM_CHAR, unit, 1));
                }
                if self.rng.chance(20) {
                    let control = self.pick(&[1, 3, 8, 13, 27, 127]);
                    self.push(Op::Send(WM_CHAR, control, 1));
                }
            }
            9 => {
                let character = self.pick(&[0xFFFF, 0x41, 0xD55C, 0x1F600, 0x10FFFF, 0xE9]);
                self.push(Op::Send(WM_UNICHAR, character, 0));
            }
            10 => self.push(Op::Key { message: WM_KEYUP, key: 65, l_param: 1, modifiers }),
            _ => self.select(),
        }
    }

    fn mouse(&mut self) {
        let (x, y) = self.point();
        let modifiers = self.modifiers();
        let mut keys = 0;
        for (key, flag) in [(VK_SHIFT, 4), (VK_CONTROL, 8)] {
            if modifiers.contains(&key.into()) {
                keys |= flag;
            }
        }
        if self.rng.chance(25) {
            let time = self.pick(&[10, 100, 2000]);
            self.push(change("time passes", move |session| session.message_time.set(session.message_time.get() + time)));
        }
        let mouse = |message, x, y| Op::Mouse { message, keys, x, y, modifiers: modifiers.clone() };
        match self.rng.below(16) {
            0..=2 => {
                self.push(mouse(WM_LBUTTONDOWN, x, y));
                for _ in 0..self.rng.below(4) {
                    let (x, y) = self.point();
                    self.push(mouse(WM_MOUSEMOVE, x, y));
                }
                let (x, y) = if self.rng.chance(40) { (x, y) } else { self.point() };
                self.push(mouse(WM_LBUTTONUP, x, y));
            }
            3 => {
                // Once more at the same place, for words and lines
                for _ in 0..self.rng.range(2, 4) {
                    self.push(mouse(WM_LBUTTONDOWN, x, y));
                    self.push(mouse(WM_LBUTTONUP, x, y));
                }
            }
            4 => self.push(mouse(WM_LBUTTONDOWN, x, y)),
            5 => self.push(mouse(WM_LBUTTONUP, x, y)),
            6 => {
                // A second time without a move
                for _ in 0..self.rng.range(1, 3) {
                    self.push(mouse(WM_MOUSEMOVE, x, y));
                }
            }
            7 => self.push(mouse(WM_RBUTTONDOWN, x, y)),
            8 => self.push(Op::Send(WM_MOUSELEAVE, 0, 0)),
            9 | 10 => {
                if self.rng.chance(20) {
                    let lines = self.pick(&[3, u32::MAX]);
                    self.push(change("lines of the wheel", move |session| session.wheel_lines.set(lines)));
                    self.push(Op::Send(WM_SETTINGCHANGE, 0, 0));
                    // Low enough for more than a page of text
                    self.push(Op::Place(10, 20, 300, 60));
                }
                let message = if self.rng.chance(30) { WM_MOUSEHWHEEL } else { WM_MOUSEWHEEL };
                let delta = self.pick(&[120, -120, 240, -360, 40, -50, 70]);
                let keys = self.pick(&[0, 0, 0, 4, 8]);
                let inside = self.rng.chance(80);
                self.push(Op::Wheel { message, delta, keys, inside });
            }
            11 | 12 => {
                let at = (!self.rng.chance(10)).then_some((x, y));
                if self.rng.chance(20) {
                    let enabled = self.rng.chance(50).into();
                    self.push(send(Message::SetDragDropEnabled, enabled, 0));
                    self.push(send(Message::SelectAll, 0, 0));
                }
                if self.rng.chance(20) {
                    self.push(send(Message::StyleSetHotSpot, 1, 1));
                    self.push(send(Message::SetEmptySelection, 0, 0));
                    self.push(send(Message::StartStyling, 0, 0));
                    self.push(Op::Within(Message::SetStyling, 60, 1));
                }
                self.push(Op::Cursor(at));
                let hit = if self.rng.chance(85) { HTCLIENT } else { HTVSCROLL };
                self.push(Op::Send(WM_SETCURSOR, 0, point_param(hit as i32, WM_MOUSEMOVE as i32)));
                if self.rng.chance(20) {
                    let cursor = self.pick(&[-1, 2, 4, 7]);
                    self.push(send(Message::SetCursor, cursor as usize, 0));
                }
            }
            13 => {
                let at = self.rng.chance(70).then_some((x, y));
                if self.rng.chance(30) {
                    let kind = self.rng.below(3);
                    self.push(send(Message::UsePopUp, kind, 0));
                }
                self.push(Op::ContextMenu(at));
                if self.rng.chance(50) {
                    let command = self.rng.range(9, 17) as usize;
                    self.push(Op::Send(WM_COMMAND, command, 0));
                }
            }
            14 => self.push(Op::Send(WM_CAPTURECHANGED, 0, 0)),
            _ => {
                // For dwelling
                self.push(Op::Cursor(Some((x, y))));
                self.push(Op::Timer(6));
                if self.rng.chance(50) {
                    self.keys();
                }
            }
        }
    }

    fn compose(&mut self) {
        let word = self.pick(&["ㅎ", "하", "한글", "漢字", "にほん", "日本", "a", "", "a😀b", "é"]);
        let composition = wide(word);
        let result = if self.rng.chance(70) { wide(self.pick(&["한", "日本語", "x", "", "😀"])) } else { composition.clone() };
        let attribute = |rng: &mut Rng| [ATTR_INPUT, ATTR_TARGET_CONVERTED, ATTR_CONVERTED, ATTR_TARGET_NOTCONVERTED, 4, 9][rng.below(6)] as u8;
        let only = attribute(&mut self.rng);
        let one_kind = self.rng.chance(50);
        let attributes: Vec<u8> = composition.iter().map(|_| if one_kind { only } else { attribute(&mut self.rng) }).collect();
        let caret = self.rng.below(composition.len() + 2) as i32;
        let error = self.rng.chance(4).then(|| self.rng.range(-2, -1) as i32);
        self.push(change("composition", move |session| {
            session.composition.replace(test_support::Composition { text: composition.clone(), result: result.clone(), attributes: attributes.clone(), caret, error });
        }));
    }

    fn input(&mut self) {
        match self.rng.below(17) {
            0..=6 => {
                if self.rng.chance(40) {
                    self.push(Op::Send(WM_IME_STARTCOMPOSITION, 0, 0));
                }
                let read_only = self.rng.chance(8);
                if read_only {
                    self.push(send(Message::SetReadOnly, 1, 0));
                }
                for _ in 0..self.rng.range(1, 3) {
                    self.compose();
                    let flags = self.pick(&[GCS_COMPSTR, GCS_COMPSTR | GCS_CURSORPOS, GCS_COMPSTR | GCS_CURSORPOS | CS_NOMOVECARET, GCS_RESULTSTR, GCS_RESULTSTR | GCS_COMPSTR, 0]);
                    self.push(Op::Send(WM_IME_COMPOSITION, 0, flags as isize));
                    if self.rng.chance(20) {
                        self.push(Op::Reconvert(IMR_DOCUMENTFEED as usize));
                    }
                    if self.rng.chance(15) {
                        self.push(Op::Paint(None));
                    }
                }
                if self.rng.chance(60) {
                    self.push(Op::Send(WM_IME_ENDCOMPOSITION, 0, 0));
                }
                if read_only {
                    self.push(send(Message::SetReadOnly, 0, 0));
                }
            }
            7 => {
                let code_page = self.pick(&[949, 1361, 932, 1252, 0]);
                self.push(change("keyboard", move |session| session.keyboard_code_page.set(code_page)));
            }
            8 => {
                let mode = self.rng.below(2);
                self.push(send(Message::SetIMEInteraction, mode, 0));
            }
            9 | 10 => {
                // No selection lets the input method choose the target.
                let target = self.rng.chance(60).then(|| (self.rng.range(0, 4) as u32, self.rng.range(0, 6) as u32 * 2));
                let refuses = self.rng.chance(10);
                self.push(change("reconversion", move |session| {
                    session.reconvert_target.set(target);
                    if refuses {
                        session.answers.borrow_mut().push(("QueryReconvert", 1));
                    }
                }));
                self.push(Op::Reconvert(IMR_RECONVERTSTRING as usize));
                self.push(change("no target", |session| session.reconvert_target.set(None)));
            }
            11 => self.push(Op::Reconvert(IMR_DOCUMENTFEED as usize)),
            12 | 13 => {
                let chosen = self.pick(&["漢", "字", ""]);
                let chosen: Vec<u16> = if chosen.is_empty() { Vec::new() } else { wide(chosen).into_iter().chain([0]).collect() };
                let refuses = self.rng.chance(20);
                self.push(change("Hanja", move |session| {
                    session.escape_text.replace(chosen.clone());
                    if refuses {
                        session.answers.borrow_mut().push(("ImmEscape", 1));
                    }
                }));
                let key = if self.rng.chance(90) { VK_HANJA } else { VK_HANGUL };
                self.push(Op::Send(WM_IME_KEYDOWN, key.into(), 0));
            }
            14 => {
                let shown = self.rng.below(2);
                self.push(Op::Send(WM_IME_SETCONTEXT, shown, 0xC000_000F_u32 as isize));
            }
            15 => {
                let message = self.pick(&[WM_IME_NOTIFY, WM_INPUTLANGCHANGE, WM_INPUTLANGCHANGEREQUEST]);
                self.push(Op::Send(message, 1, 2));
                self.push(Op::Send(WM_IME_REQUEST, 1, 0));
            }
            _ => {
                let none = self.rng.chance(30);
                self.push(change("input context", move |session| session.no_input_context.set(none)));
            }
        }
        if self.rng.chance(30) {
            self.select();
        }
    }

    fn clipboard(&mut self) {
        match self.rng.below(12) {
            0..=2 => {
                let message = self.pick(&[
                    Message::Copy,
                    Message::Cut,
                    Message::CopyAllowLine,
                    Message::CutAllowLine,
                    Message::LineCopy,
                    Message::LineCut,
                    Message::SelectionDuplicate,
                ]);
                self.push(send(message, 0, 0));
            }
            3 | 4 => self.push(send(Message::Paste, 0, 0)),
            5 => {
                let message = self.pick(&[WM_COPY, WM_CUT, WM_PASTE, WM_CLEAR, WM_UNDO]);
                self.push(Op::Send(message, 0, 0));
            }
            6 | 7 => {
                let words = wide(&self.words(6));
                let has_text = self.rng.chance(90);
                let borland = self.pick(&[vec![], vec![2u8], vec![1], vec![2, 2]]);
                let marks: Vec<&'static str> = ["MSDEVColumnSelect", "MSDEVLineSelect", "VisualStudioEditorOperationsLineCutCopyClipboardTag"]
                    .into_iter()
                    .filter(|_| self.rng.chance(15))
                    .collect();
                self.push(change("another program copies", move |session| {
                    session.forget_clipboard();
                    if has_text {
                        session.put(CF_UNICODETEXT.into(), &test_support::wide_bytes(&words));
                    }
                    if !borland.is_empty() {
                        session.put(session.format("Borland IDE Block Type"), &borland);
                    }
                    for mark in &marks {
                        session.put(session.format(mark), &[]);
                    }
                }));
            }
            8 => {
                let times = if self.rng.chance(20) { 8 } else { self.rng.range(1, 7) };
                self.push(change("the clipboard is in use", move |session| {
                    session.answers.borrow_mut().retain(|(call, _)| *call != "Open");
                    (0..times).for_each(|_| session.answers.borrow_mut().push(("Open", 1)));
                }));
            }
            9 => self.push(Op::Send(WM_USER + 50, 0, 0)),
            10 => self.push(send(Message::CanPaste, 0, 0)),
            _ => self.push(text(Message::CopyText, 5, "some\0text")),
        }
        if self.rng.chance(50) {
            self.select();
        }
    }

    fn edit(&mut self) {
        let position = self.position();
        match self.rng.below(21) {
            0 => self.push(Op::GetSel),
            1 => self.push(Op::ExGetSel),
            2 => {
                let (min, max) = if self.rng.chance(20) { (0, -1) } else { (self.position() as i32, self.position() as i32) };
                self.push(Op::ExSetSel(min, max));
            }
            3 => {
                let (start, end) = if self.rng.chance(20) { (0, -1) } else { (self.position(), self.position()) };
                self.push(Op::Send(EM_SETSEL, start as usize, end));
            }
            4 => self.push(Op::Send(EM_LINEFROMCHAR, position as usize, 0)),
            5 => self.push(Op::Send(WM_USER + 54, 0, position)),
            6 | 7 => {
                let room = self.rng.below(70);
                self.push(Op::Send(WM_GETTEXTLENGTH, 0, 0));
                self.push(Op::Fetch(WM_GETTEXT, room, room * 2));
            }
            8 => {
                let words = self.document_text(5);
                self.push(Op::Text(WM_SETTEXT, 0, words));
            }
            9 => {
                let words = self.words(4);
                let length = if self.rng.chance(50) { -1 } else { self.rng.range(0, words.len() as i64) as isize };
                self.push(send(Message::SetLengthForEncode, length as usize, 0));
                self.push(Op::EncodedFromUtf8(words.into_bytes()));
            }
            10 => {
                let (start, end) = (self.position().max(0), self.position().max(0));
                self.push(send(Message::SetTargetRange, start as usize, end));
                self.push(Op::Send(m(Message::TargetAsUTF8), 0, 0));
                self.push(Op::Fetch(m(Message::TargetAsUTF8), 0, 1000));
            }
            11 | 12 => {
                let message = self.pick(&[Message::UpperCase, Message::LowerCase]);
                self.push(send(message, 0, 0));
            }
            13 | 14 => {
                // Look for text without regard to case.
                let flags = self.pick(&[0, 4, 2]);
                let word = self.pick(&WORDS);
                let word = self.pick(&[word.to_uppercase(), word.to_lowercase(), word.to_owned()]);
                let word = encode(self.code_page, &word);
                self.push(send(Message::SetSearchFlags, flags, 0));
                self.push(send(Message::TargetWholeDocument, 0, 0));
                self.push(text(Message::SearchInTarget, word.len(), word));
                self.push(send(Message::GetTargetStart, 0, 0));
            }
            15 => {
                let words = self.document_text(3);
                self.push(Op::Text(EM_REPLACESEL, 0, words));
                self.push(Op::Fetch(WM_USER + 62, 0, 400)); // EM_GETSELTEXT
            }
            16 => {
                let message = self.pick(&[WM_USER + 63, 0xC6, 0xCD, 0xCE, 0xBA, 0xBB, 0xB6, 0xB7, 0xCF]);
                let first = self.rng.below(3);
                let second = self.rng.range(-2, 2) as isize;
                self.push(Op::Send(message, first, second));
            }
            17 => {
                let message = self.pick(&[m(Message::GetLength), m(Message::GetCurrentPos), m(Message::LineScroll), m(Message::Undo), 9999]);
                self.push(Op::Direct(message, 0, 1));
            }
            18 => {
                let words = self.document_text(4);
                self.push(text(Message::InsertText, position as usize, words));
            }
            19 => {
                let code = self.pick(&[Notification::UpdateUI, Notification::CharAdded, Notification::Painted, Notification::StyleNeeded, Notification::DwellStart, Notification::DoubleClick, Notification::FocusIn]);
                let place = self.rng.below(60);
                let messages = self.pick(&[
                    vec![(m(Message::GotoPos), place, 0)],
                    vec![(m(Message::SetEmptySelection), place, 0), (m(Message::ScrollCaret), 0, 0)],
                    vec![(m(Message::DeleteRange), 0, 1)],
                    vec![(m(Message::SetFirstVisibleLine), 3, 0)],
                    vec![(WM_GETTEXTLENGTH, 0, 0), (EM_SETSEL, 1, 4)],
                    vec![(m(Message::SetZoom), 2, 0), (m(Message::GrabFocus), 0, 0)],
                ]);
                self.push(Op::Reaction(code.0, messages));
            }
            _ => self.push(Op::Fetch(m(Message::GetBoostRegexErrmsg), 5, 16)),
        }
        if self.rng.chance(40) {
            self.select();
        }
    }

    fn window(&mut self) {
        match self.rng.below(22) {
            0 | 1 => {
                let code = self.pick(&[SB_LINEUP, SB_LINEDOWN, SB_PAGEUP, SB_PAGEDOWN, SB_TOP, SB_BOTTOM, SB_THUMBPOSITION, SB_THUMBTRACK, SB_ENDSCROLL]);
                let message = self.pick(&[WM_VSCROLL, WM_HSCROLL]);
                self.push(Op::Send(message, code as usize, 0));
            }
            2 | 3 => {
                let (width, height) = (self.rng.range(0, 600) as i32, self.rng.range(0, 400) as i32);
                self.push(Op::Place(10, 20, width, height));
            }
            4 => self.push(Op::Place(10, 20, 320, 200)),
            5 => {
                let show = self.rng.chance(70);
                self.push(Op::Show(show));
            }
            6..=8 => {
                let (x, y) = self.point();
                let area = self.rng.chance(60).then(|| [x, y, x + self.rng.range(1, 200) as i32, y + self.rng.range(1, 60) as i32]);
                self.push(Op::Paint(area));
            }
            9 => {
                let same = self.rng.chance(70);
                self.push(Op::PrintClient(same));
            }
            10 | 11 => self.push(Op::Pump),
            12 => {
                let timer = self.rng.range(1, 8) as usize;
                self.push(Op::Timer(timer));
            }
            13 => {
                let (lines, chars) = (self.pick(&[3, 0, 1, u32::MAX, 7]), self.pick(&[3, 0, 1, 99]));
                let (vanishes, contrast) = (self.rng.chance(50), self.pick(&[1400, 999, 1000, 2200, 2201]));
                self.push(change("settings", move |session| {
                    session.wheel_lines.set(lines);
                    session.wheel_chars.set(chars);
                    session.mouse_vanishes.set(vanishes);
                    session.contrast.set(contrast);
                }));
                self.push(Op::Send(WM_SETTINGCHANGE, 0, 0));
            }
            14 => {
                let dpi = self.pick(&[96, 120, 144, 192]);
                // The second of them counts
                self.push(Op::Send(WM_DPICHANGED, 96 | dpi << 16, 0));
            }
            15 => {
                let (dpi, scale) = (self.pick(&[0, 96, 144]), self.pick(&[0, 100, 150, 250, -1]));
                self.push(Op::Dpi(dpi, scale));
                self.push(Op::Send(WM_DPICHANGED_AFTERPARENT, 0, 0));
                self.push(Op::Send(WM_NCPAINT, 1, 0));
            }
            16 => {
                let message = self.pick(&[
                    WM_GETDLGCODE,
                    WM_ERASEBKGND,
                    WM_SYSCOLORCHANGE,
                    WM_THEMECHANGED,
                    WM_GETMINMAXINFO,
                    WM_SYSCOMMAND,
                    WM_MOUSEACTIVATE,
                    WM_NCHITTEST,
                    WM_NCLBUTTONDOWN,
                    WM_NCMOUSEMOVE,
                    WM_MBUTTONDOWN,
                ]);
                // GETMINMAXINFO has a structure.
                if message != WM_GETMINMAXINFO {
                    self.push(Op::Send(message, 0, 0));
                }
            }
            17 => {
                self.push(Op::Send(WM_SETREDRAW, 0, 0));
                let words = self.document_text(30);
                self.push(text(Message::AppendText, words.len(), words));
                self.push(Op::Send(WM_SETREDRAW, 1, 0));
            }
            18 => {
                let own = self.rng.chance(50);
                self.push(Op::Focus(own));
            }
            19 => {
                let message = self.pick(&[Message::LineScroll, Message::SetXOffset, Message::SetFirstVisibleLine]);
                let (first, second) = (self.rng.range(0, 60) as usize, self.rng.range(-3, 5) as isize);
                self.push(send(message, first, second));
            }
            20 => {
                let (busy, step) = (self.rng.chance(30), self.pick(&[0.0, 1.0 / 1024.0, 1.0 / 64.0]));
                let ticks = self.pick(&[0, 20, 49, 50, 51]);
                self.push(change("pace", move |session| {
                    session.input_waits.set(busy);
                    session.clock_step.set(step);
                    session.ticks.set(session.ticks.get() + ticks);
                }));
                let started = self.pick(&[0, 100_000, 99_900, 100_020, 100_040]);
                self.push(Op::Send(5001, started, 0));
            }
            _ => {
                let identifier = self.rng.range(1, 99) as usize;
                self.push(send(Message::SetIdentifier, identifier, 0));
            }
        }
    }

    fn direct2d(&mut self) {
        match self.rng.below(8) {
            0 | 1 => {
                let technology = self.pick(&[0, 1, 2, 3, 4, 4, 5]);
                self.push(send(Message::SetTechnology, technology, 0));
            }
            2 | 3 => {
                let call = self.pick(&[
                    "LoadD2D",
                    "CreateMonitorRenderingParams",
                    "CreateCustomRenderingParams",
                    "CreateHwndRenderTarget",
                    "CreateDCRenderTarget",
                    "BindDC",
                    "CreateD3D",
                    "CreateDevice",
                    "CreateDeviceContext",
                    "GetAdapter",
                    "GetParent",
                    "CreateSwapChainForHwnd",
                    "GetBuffer",
                    "CreateBitmapFromDxgiSurface",
                    "ResizeBuffers",
                    "Resize",
                    "Present1",
                    "EndDraw",
                    "EndDraw",
                ]);
                let result = self.rng.range(1, 2);
                self.push(answer(call, result));
            }
            4 => {
                let mode = self.rng.below(4);
                self.push(send(Message::SetBidirectional, mode, 0));
                self.push(send(Message::GetBidirectional, 0, 0));
            }
            _ => self.window(),
        }
        if self.rng.chance(50) {
            self.push(Op::Paint(None));
        }
    }

    fn popups(&mut self) {
        let (x, y) = self.point();
        match self.rng.below(13) {
            0 | 1 => {
                let place = self.position().max(0) as usize;
                let words = self.words(5);
                self.push(text(Message::CallTipShow, place, format!("\u{1}tip\u{2} {words}\nsecond")));
            }
            2 => self.push(Op::CallTip(WM_PAINT, 0, 0)),
            3 => {
                let at = point_param(x, y);
                self.push(Op::CallTip(WM_LBUTTONDOWN, 0, at));
            }
            4 => {
                let message = self.pick(&[WM_NCLBUTTONDOWN, WM_NCLBUTTONDBLCLK]);
                self.push(Op::CallTip(message, 2, point_param(120 + x / 10, 130 + y / 10)));
            }
            5 => {
                self.push(Op::CallTip(WM_NCHITTEST, 0, 0));
                self.push(Op::CallTip(WM_SETCURSOR, 0, 1));
                self.push(Op::CallTip(WM_ERASEBKGND, 0, 0));
            }
            6 => self.push(send(Message::CallTipCancel, 0, 0)),
            7 | 8 => {
                let typed = self.rng.below(3);
                self.push(text(Message::AutoCShow, typed, "alpha beta?1 gamma one onerous oneself three"));
            }
            9 => {
                let delta = self.pick(&[120, -120]);
                self.push(Op::Wheel { message: WM_MOUSEWHEEL, delta, keys: 0, inside: true });
            }
            10 => {
                let message = self.pick(&[Message::AutoCCancel, Message::AutoCComplete, Message::AutoCGetCurrent]);
                self.push(send(message, 0, 0));
            }
            11 => {
                self.push(text(Message::RegisterImage, 1, XPM));
                self.push(text(Message::UserListShow, 3, "red green?1 blue"));
            }
            _ => {
                let own = self.rng.chance(50);
                self.push(Op::Focus(own));
                self.push(text(Message::CallTipShow, 0, "tip"));
                self.push(Op::FocusToCallTip);
            }
        }
        if self.rng.chance(40) {
            self.keys();
        }
    }

    fn drag_point(&mut self) -> (u32, i32, i32) {
        let (x, y) = self.point();
        (self.pick(&[0, 1, 8 | 1, 4 | 1, 32 | 1, 2]), x, y)
    }

    fn drag(&mut self) {
        match self.rng.below(12) {
            0..=2 => {
                let words = wide(&self.words(4));
                let (has_text, rectangular) = (self.rng.chance(90), self.rng.chance(20));
                let failure = if self.rng.chance(12) { self.rng.range(1, 2) } else { 0 };
                self.push(change("another program drags", move |session| {
                    session.dropped_text.replace(has_text.then(|| words.clone()));
                    session.dropped_rectangular.set(rectangular);
                    session.answers.borrow_mut().retain(|(call, _)| *call != "Dropped");
                    session.answers.borrow_mut().push(("Dropped", failure));
                }));
                let (keys, x, y) = self.drag_point();
                self.push(Op::Drag(DragStep::Enter { own: false, keys, x, y }));
                for _ in 0..self.rng.below(3) {
                    let (keys, x, y) = self.drag_point();
                    self.push(Op::Drag(DragStep::Over { keys, x, y }));
                }
                if self.rng.chance(30) {
                    self.push(Op::Paint(None));
                }
                let (keys, x, y) = self.drag_point();
                let dropped = self.rng.chance(75);
                self.push(Op::Drag(if dropped { DragStep::Drop { own: false, keys, x, y } } else { DragStep::Leave }));
            }
            3..=8 => {
                let mut steps = Vec::new();
                for _ in 0..self.rng.range(1, 6) {
                    let (keys, x, y) = self.drag_point();
                    let format = self.pick(&[CF_UNICODETEXT, 1]);
                    let (aspect, index, medium) = (self.pick(&[1, 1, 2]), self.pick(&[-1, -1, 0]), self.pick(&[1, 1, 4]));
                    steps.push(match self.rng.below(11) {
                        0 => DragStep::QueryContinue { escape: self.rng.chance(30), keys },
                        1 => DragStep::Feedback(keys),
                        2 | 3 => DragStep::Enter { own: true, keys, x, y },
                        4 | 5 => DragStep::Over { keys, x, y },
                        6 => DragStep::Leave,
                        7 => DragStep::Drop { own: true, keys, x, y },
                        8 => DragStep::Query(format, aspect, index, medium),
                        9 => DragStep::Get(format, aspect, index, medium),
                        _ => DragStep::Formats(self.pick(&[DATADIR_GET, DATADIR_GET, DATADIR_SET]) as u32, self.pick(&[&[1, 1, 0, 3][..], &[-1, 2], &[2]])),
                    });
                }
                let result = self.pick(&[0x0004_0100, 0x0004_0100, 0x0004_0101, 0, -1]);
                let effect = self.pick(&[0, 1, 2, 2]);
                self.push(Op::DragScript(steps, result, effect));
                self.push(send(Message::SetSel, 1, 40));
                // Press on the selection and move until it is dragged.
                let mouse = |message, x, y| Op::Mouse { message, keys: 1, x, y, modifiers: Vec::new() };
                self.push(mouse(WM_LBUTTONDOWN, 30, 5));
                // Up to and over the threshold of the system
                let (x, y) = self.pick(&[(33, 6), (34, 5), (35, 5), (30, 9), (30, 10)]);
                self.push(mouse(WM_MOUSEMOVE, x, y));
                if self.rng.chance(70) {
                    self.push(mouse(WM_MOUSEMOVE, 60, 20));
                }
                self.push(mouse(WM_LBUTTONUP, 60, 20));
            }
            9 => {
                let enabled = self.rng.chance(60).into();
                self.push(send(Message::SetDragDropEnabled, enabled, 0));
            }
            10 => {
                let read_only = self.rng.chance(30).into();
                self.push(send(Message::SetReadOnly, read_only, 0));
            }
            _ => self.select(),
        }
    }

    fn step(&mut self, theme: Theme) {
        match theme {
            Theme::Keys => self.keys(),
            Theme::Mouse => self.mouse(),
            Theme::Input => self.input(),
            Theme::Clipboard => self.clipboard(),
            Theme::Edit => self.edit(),
            Theme::Window => self.window(),
            Theme::Direct2D => self.direct2d(),
            Theme::Popups => self.popups(),
            Theme::Drag => self.drag(),
            Theme::Everything => {
                let theme = self.pick(&[
                    Theme::Keys,
                    Theme::Mouse,
                    Theme::Input,
                    Theme::Edit,
                    Theme::Window,
                    Theme::Direct2D,
                    Theme::Popups,
                    Theme::Clipboard,
                    Theme::Drag,
                ][..if self.wraps { 7 } else { 9 }]);
                self.step(theme);
            }
        }
    }
}

/// The scripts to run: those of every time, as many times more as NOTEX_WIN_ORACLE_ROUNDS
/// says, or only the one that NOTEX_WIN_ORACLE_SEED names.
fn seeds(scripts: u64) -> std::ops::Range<u64> {
    let variable = |name| std::env::var(name).ok().and_then(|value| value.parse().ok());
    match variable("NOTEX_WIN_ORACLE_SEED") {
        Some(seed) => seed..seed + 1,
        None => 0..scripts * variable("NOTEX_WIN_ORACLE_ROUNDS").unwrap_or(1),
    }
}

/// `expected` are the starts of lines that must be in the logs, so that no change makes the
/// scripts harmless.
fn compare_theme(theme: Theme, scripts: u64, steps: usize, mut expected: Vec<&'static str>) {
    on_bench(move || {
        let (mut lines, mut operations) = (0, 0);
        for seed in seeds(scripts) {
            let mut generator = Generator::new(seed * 64 + theme as u64, theme);
            generator.set_up();
            for _ in 0..steps {
                generator.step(theme);
                if generator.rng.chance(15) {
                    generator.push(Op::Pump);
                }
                if generator.rng.chance(10) {
                    generator.push(Op::Paint(None));
                }
            }
            operations += generator.ops.len();
            let log = compare(&format!("{theme:?} seed {seed}"), &generator.ops);
            lines += log.len();
            expected.retain(|start| !log.iter().any(|line| line.starts_with(start)));
        }
        assert!(expected.is_empty() || std::env::var_os("NOTEX_WIN_ORACLE_SEED").is_some(), "never came: {expected:?}");
        eprintln!("{theme:?}: {operations} operations, {lines} lines");
    });
}

#[test]
fn keys_match_original() {
    compare_theme(Theme::Keys, 60, 40, vec![
        "WM_NOTIFY 77 main 77 2001",
        "SetCursor none",
        "WM_COMMAND 77 768 main",
        "DefWindowProc main 0x104",
        "SetCoalescableTimer",
    ]);
}

#[test]
fn mouse_matches_original() {
    compare_theme(Theme::Mouse, 60, 30, vec![
        "SetCursor ibeam",
        "SetCursor arrow",
        "SetCursor own",
        "SetCursor hand",
        "TrackPopupMenu",
        "TrackMouseEvent",
        "WM_NOTIFY 77 main 77 2006",
        "WM_NOTIFY 77 main 77 2010",
        "WM_NOTIFY 77 main 77 2016",
        "WM_NOTIFY 77 main 77 2019",
        "DefWindowProc main 0x20a",
    ]);
}

#[test]
fn input_method_matches_original() {
    compare_theme(Theme::Input, 80, 25, vec![
        "ImmSetCompositionWindow",
        "ImmSetCandidateWindow",
        "ImmSetCompositionFont",
        "ImmSetCompositionString",
        "ImmNotifyIME 21 4",
        "ImmEscape 0x1008",
        "GetHangulOfHanja",
        "reconvert",
        "DefWindowProc main 0x281",
    ]);
}

#[test]
fn clipboard_matches_original() {
    compare_theme(Theme::Clipboard, 60, 35, vec![
        "SetClipboardData text",
        "SetClipboardData MSDEVColumnSelect",
        "SetClipboardData MSDEVLineSelect",
        "SetClipboardData Borland",
        "SetClipboardData Visual",
        "Sleep 64",
        "GetClipboardData Borland",
    ]);
}

#[test]
fn edit_messages_match_original() {
    compare_theme(Theme::Edit, 60, 40, vec![
        "selection",
        "range",
        "fetched",
        "behind it",
        "encoded",
        "direct",
        "reaction",
    ]);
}

#[test]
fn window_matches_original() {
    compare_theme(Theme::Window, 60, 40, vec![
        "AllocatePixMap",
        "posted main 0x138a",
        "posted main 0x1389",
        "MsgWait",
        "DefWindowProc main 0x112",
        "KillTimer",
    ]);
}

#[test]
fn direct2d_matches_original() {
    compare_theme(Theme::Direct2D, 80, 35, vec![
        "CreateHwndRenderTarget",
        "CreateDCRenderTarget",
        "CreateSwapChainForHwnd",
        "Present1",
        "ResizeBuffers",
        "Resize ",
        "BindDC",
        "SetRenderingParams 1 0",
        "SetRenderingParams 1 1",
        "Layout",
    ]);
}

#[test]
fn popups_match_original() {
    compare_theme(Theme::Popups, 60, 30, vec![
        "WM_NOTIFY 77 main 77 2021",
        "WM_NOTIFY 77 main 77 2022",
        "WM_NOTIFY 77 main 77 2014",
        "posted list",
    ]);
}

#[test]
fn drag_and_drop_matches_original() {
    compare_theme(Theme::Drag, 60, 25, vec![
        "DoDragDrop",
        "Query",
        "Get(13, 1, -1, 1)",
        "Next 0 1",
        "Next 1 0",
        "Format 13 1 -1 1",
        "Drop { own: true",
        "Drop { own: false",
        "QueryGetData",
        "GetData",
        "Feedback",
    ]);
}

#[test]
fn everything_together_matches_original() {
    compare_theme(Theme::Everything, 60, 60, vec![
        "DoDragDrop",
        "TrackPopupMenu",
        "SetClipboardData text",
        "ImmSetCandidateWindow",
        "Present1",
    ]);
}

/// Every character of every code page, alone and in pairs.
#[test]
fn case_folding_matches_original() {
    on_bench(|| {
        let mut encodings: Vec<(u32, isize)> = CHARACTER_SETS.into_iter().map(|character_set| (0, character_set)).collect();
        encodings.extend(CODE_PAGES.into_iter().filter(|&code_page| code_page != 0).flat_map(|code_page| [(code_page, 0), (code_page, 1)]));
        // Single characters, and pairs that begin with anything outside ASCII
        let single: Vec<u8> = (1..=255).flat_map(|byte| [byte, b' ']).collect();
        let pairs: Vec<u8> = (0x80..=0xFF).flat_map(|first| (1..=0xFF).flat_map(move |second| [first, second, b'A'])).collect();
        let fold = |side: Side| -> Vec<Vec<u8>> {
            let bench = Bench::new(side);
            let mut results = Vec::new();
            for &(code_page, character_set) in &encodings {
                bench.run(&send(Message::SetCodePage, code_page as usize, 0));
                bench.run(&send(Message::StyleSetCharacterSet, 32, character_set));
                for text in [&single, &pairs] {
                    // Not a length of characters for UTF-8, which is folded elsewhere
                    if code_page == UTF8 {
                        continue;
                    }
                    let mut folded = vec![0u8; text.len()];
                    match side {
                        Side::Original => unsafe { notex_win_oracle_fold(bench.hwnd, text.as_ptr(), text.len(), folded.as_mut_ptr()) },
                        Side::Port => {
                            // SAFETY: the pointer of the window, which exists.
                            let window = unsafe { &*ptr::with_exposed_provenance::<ScintillaWin>(bench.direct.2 as usize) };
                            window.case_folder_for_encoding(&window.base).fold(&mut folded, text);
                        }
                    }
                    results.push(folded);
                }
            }
            bench.finish();
            results
        };
        let (original, port) = (fold(Side::Original), fold(Side::Port));
        assert!(original == port);
        // A full width letter, which a style with the default character set leaves to the
        // encoding of the document
        assert!(original.iter().any(|folded| folded.windows(3).any(|units| units == [0xA3, 0xE1, b'a']) && folded.windows(3).all(|units| units != [0xA3, 0xC1, b'a'])));
    });
}

/// The message of the last error of a regular expression, with the same message on both
/// sides.
#[test]
fn regular_expression_error_matches_original() {
    on_bench(|| {
        let mut doc = Document::new(document_option::DEFAULT);
        doc.set_regex_search(Some(Box::new(RustRegexSearch::new())));
        assert_eq!(doc.find_text(0, 0, b"(", find_option::REG_EXP, &mut 1), Ok(-2));
        let message = exception_message();
        assert!(!message.is_empty());
        unsafe { notex_win_oracle_set_exception_message(message.as_ptr(), message.len()) };
        let mut ops: Vec<Op> = [0, 1, 2, 10, 600].map(|room| Op::Fetch(m(Message::GetBoostRegexErrmsg), room, 600)).into();
        ops.push(Op::Send(m(Message::GetBoostRegexErrmsg), 0, 0));
        compare("the error of a regular expression", &ops);
        unsafe { notex_win_oracle_set_exception_message(ptr::null(), 0) };
    });
}

/// Why the differential tests prepare the original again each time: it registers the class
/// of call tips once in a process, although releasing the resources unregisters it.
#[test]
fn only_the_port_shows_call_tips_after_registering_again() {
    on_bench(|| {
        let shows_tip = |side: Side| {
            let bench = Bench::registered(side);
            bench.run(&text(Message::CallTipShow, 0, "tip"));
            let shown = !bench.find_popups()[1].is_null();
            bench.finish();
            shown
        };
        unsafe { notex_win_oracle_prepare_again() };
        assert!(shows_tip(Side::Original));
        assert!(!shows_tip(Side::Original));
        assert!(shows_tip(Side::Port));
        assert!(shows_tip(Side::Port));
    });
}
