// Unit tests for the Rust port of Scintilla's ScintillaBase.
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file describes the conditions under which this software
// may be distributed.
//
// The differential tests against the original C++ are in
// tests/sci_base_application_reference.rs; these check behaviour that can be stated by
// hand, and the places where the original uses memory that is not its own or calls what is
// not there and the port deliberately does not.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use super::document::Status;
use super::editor::{Editor, EditorResult, Message, NotificationData, SelectionText};
use super::editor_tests::FakeWindow;
use super::geometry::{PRectangle, Point};
use super::platform_window::{ListBoxEventType, PopUpMenu, Window};
use super::popup_tests::FakeList;
use super::scintilla_base::{ScintillaBase, ScintillaBaseHost, Windows, IDCMD_CUT, IDCMD_PASTE, IDCMD_SELECT_ALL, IDCMD_UNDO};
use super::scintilla_types::{CharacterSource, Notification, Technology};
use super::surface::{set_platform, DefaultPlatform, Surface, WindowId};
use super::view_layer_tests::CallLog;
use super::{Line, Position};
use crate::lexlib::document::{Document, IDocument};
use crate::lexlib::lexer::{into_raw, Lexer};

#[derive(Default)]
struct FakeMenu(Cell<bool>);

impl PopUpMenu for FakeMenu {
    fn create_pop_up(&self) {
        self.0.set(true);
    }
    fn destroy(&self) {
        self.0.set(false);
    }
    fn show(&self, _pt: Point, _w: &dyn Window) {
        self.destroy();
    }
}

type Answer = Box<dyn Fn(&ScintillaBase, &NotificationData)>;

/// The application and the platform: answers notifications with a function of the test.
#[derive(Default)]
struct FakeHost {
    answer: RefCell<Option<Answer>>,
    depth: Cell<i32>,
    /// The codes of notifications about lists and tips, with their text.
    notifications: RefCell<Vec<(Notification, String)>>,
    menu: RefCell<Vec<(String, i32, bool)>>,
    commands: RefCell<Vec<Message>>,
    tips: Cell<usize>,
}

impl ScintillaBaseHost for FakeHost {
    fn set_horizontal_scroll_pos(&self, _base: &ScintillaBase) {}
    fn modify_scroll_bars(&self, _base: &ScintillaBase, _n_max: Line, _n_page: Line) -> bool {
        true
    }
    fn copy(&self, _base: &ScintillaBase) {}
    fn paste(&self, _base: &ScintillaBase) -> EditorResult {
        Ok(())
    }
    fn claim_selection(&self, _base: &ScintillaBase) {}
    fn notify_change(&self, _base: &ScintillaBase) {}
    fn notify_parent(&self, base: &ScintillaBase, scn: NotificationData) {
        if (Notification::UserListSelection.0..=Notification::AutoCSelectionChange.0).contains(&scn.nmhdr.code.0) && scn.nmhdr.code.0 != Notification::UpdateUI.0 {
            // SAFETY: an item has a NUL.
            let text = if scn.text.is_null() || scn.length != 0 { String::new() } else { unsafe { CStr::from_ptr(scn.text) }.to_string_lossy().into_owned() };
            self.notifications.borrow_mut().push((scn.nmhdr.code, text));
        }
        if self.depth.replace(1) == 0 {
            if let Some(answer) = &*self.answer.borrow() {
                answer(base, &scn);
            }
            self.depth.set(0);
        }
    }
    fn copy_to_clipboard(&self, _base: &ScintillaBase, _selected_text: &SelectionText) {}
    fn set_mouse_capture(&self, _base: &ScintillaBase, _on: bool) {}
    fn have_mouse_capture(&self, _base: &ScintillaBase) -> bool {
        false
    }
    fn utf8_from_encoded(&self, _base: &ScintillaBase, encoded: &[u8]) -> Vec<u8> {
        encoded.to_vec()
    }
    fn encoded_from_utf8(&self, _base: &ScintillaBase, utf8: &[u8]) -> Vec<u8> {
        utf8.to_vec()
    }
    fn allocate_surface(&self, _base: &ScintillaBase, _technology: Technology) -> Option<Box<dyn Surface>> {
        Some(Box::new(CallLog::default()))
    }
    fn def_wnd_proc(&self, _base: &ScintillaBase, _message: Message, _w_param: usize, _l_param: isize) -> isize {
        0
    }
    fn valid_code_page(&self, _base: &ScintillaBase, _code_page: i32) -> bool {
        true
    }
    fn key_command(&self, base: &ScintillaBase, message: Message) -> EditorResult<i32> {
        self.commands.borrow_mut().push(message);
        base.base_key_command(message)
    }
    fn create_call_tip_window(&self, _base: &ScintillaBase, _rc: PRectangle) {
        self.tips.set(self.tips.get() + 1);
    }
    fn add_to_pop_up(&self, _base: &ScintillaBase, label: &str, cmd: i32, enabled: bool) {
        self.menu.borrow_mut().push((label.to_owned(), cmd, enabled));
    }
}

struct Fixture {
    base: Rc<ScintillaBase>,
    host: Rc<FakeHost>,
    list: Rc<FakeList>,
    menu: Rc<FakeMenu>,
}

impl Fixture {
    fn with_window(text: &str, main: usize) -> Self {
        set_platform(Arc::new(DefaultPlatform));
        let host = Rc::new(FakeHost::default());
        let (list, menu) = (FakeList::new(), Rc::new(FakeMenu::default()));
        let window = |id: usize| Rc::new(FakeWindow(id as WindowId));
        let windows = Windows { main: window(main), margin: window(0), list_box: list.clone(), call_tip: window(0), popup: menu.clone() };
        let weak = Rc::downgrade(&host);
        let fixture = Self { base: ScintillaBase::new(windows, weak), host, list, menu };
        fixture.send(Message::StyleClearAll, 0, 0);
        fixture.send(Message::SetCodePage, 65001, 0);
        fixture.send_text(Message::SetText, 0, text);
        fixture.send(Message::GotoPos, text.len(), 0);
        fixture
    }

    fn new(text: &str) -> Self {
        Self::with_window(text, 1)
    }

    fn answered(text: &str, answer: impl Fn(&ScintillaBase, &NotificationData) + 'static) -> Self {
        let fixture = Self::new(text);
        fixture.host.answer.replace(Some(Box::new(answer)));
        fixture
    }

    fn send(&self, message: Message, w_param: usize, l_param: isize) -> isize {
        send(&self.base, message, w_param, l_param)
    }

    fn send_text(&self, message: Message, w_param: usize, text: &str) -> isize {
        send_text(&self.base, message, w_param, text)
    }

    /// As a key that types a character, which goes through all layers.
    fn type_text(&self, text: &str) {
        for ch in text.chars() {
            Editor::insert_character(&self.base, ch.to_string().as_bytes(), CharacterSource::DirectInput).unwrap();
        }
    }

    fn press(&self, message: Message) {
        Editor::key_command(&self.base, message).unwrap();
    }

    fn text(&self) -> String {
        let length = self.send(Message::GetTextLength, 0, 0) as usize;
        let mut buffer = vec![0xffu8; length + 1];
        self.send(Message::GetText, length, buffer.as_mut_ptr() as isize);
        assert_eq!(buffer.pop(), Some(0));
        String::from_utf8(buffer).unwrap()
    }

    fn active(&self) -> bool {
        self.send(Message::AutoCActive, 0, 0) != 0
    }

    fn take_notifications(&self) -> Vec<(Notification, String)> {
        self.host.notifications.take()
    }
}

fn send(base: &ScintillaBase, message: Message, w_param: usize, l_param: isize) -> isize {
    // SAFETY: the tests pass live pointers for the messages that take them.
    unsafe { base.wnd_proc(message, w_param, l_param) }.expect("no exception")
}

fn send_text(base: &ScintillaBase, message: Message, w_param: usize, text: &str) -> isize {
    let text = CString::new(text).unwrap();
    send(base, message, w_param, text.as_ptr() as isize)
}

#[test]
fn a_list_completes_what_is_typed() {
    let f = Fixture::new("say wo");
    f.send_text(Message::AutoCShow, 2, "word work world");
    assert!(f.active());
    assert_eq!(f.list.texts(), ["word", "work", "world"]);
    assert_eq!(f.list.selected(), "word");
    f.type_text("rl");
    assert_eq!(f.list.selected(), "world");
    f.press(Message::LineUp);
    assert_eq!(f.list.selected(), "work");
    f.press(Message::LineEnd);
    assert_eq!(f.list.selected(), "world");
    f.take_notifications();
    f.press(Message::Tab);
    assert_eq!(f.text(), "say world");
    assert!(!f.active());
    assert_eq!(f.take_notifications(), [(Notification::AutoCSelection, "world".to_owned()), (Notification::AutoCCompleted, "world".to_owned())]);
    f.send(Message::Undo, 0, 0);
    assert_eq!(f.text(), "say worl");
}

#[test]
fn characters_fill_up_stop_or_narrow() {
    let f = Fixture::new("wo");
    f.send_text(Message::AutoCSetFillUps, 0, "(");
    f.send_text(Message::AutoCStops, 0, " ");
    f.send_text(Message::AutoCShow, 2, "word work");
    f.type_text("(");
    assert_eq!(f.text(), "word(");
    f.send_text(Message::AutoCShow, 0, "word work");
    f.type_text(" ");
    assert!(!f.active());
    assert_eq!(f.text(), "word( ");

    f.send(Message::AutoCSetCancelAtStart, 0, 0);
    f.send_text(Message::AutoCShow, 0, "word work");
    f.type_text("w");
    f.press(Message::DeleteBack);
    assert!(f.active());
    f.press(Message::DeleteBack); // Before the start
    assert!(!f.active());
    assert_eq!(f.text(), "word(");
}

#[test]
fn a_user_list_only_tells() {
    let f = Fixture::new("wo");
    f.send_text(Message::UserListShow, 3, "one two");
    assert_eq!(f.base.list_type(), 3);
    f.list.selection.set(1);
    f.list.notify(ListBoxEventType::DoubleClick);
    assert_eq!(f.text(), "wo");
    assert_eq!(f.take_notifications().last(), Some(&(Notification::UserListSelection, "two".to_owned())));
}

#[test]
fn completion_goes_to_each_selection() {
    let f = Fixture::new("wo\nwo");
    f.send(Message::SetMultipleSelection, 1, 0);
    f.send(Message::SetAdditionalSelectionTyping, 1, 0);
    f.send(Message::SetSelection, 2, 2);
    f.send(Message::AddSelection, 5, 5);
    f.send(Message::AutoCSetMulti, 1, 0);
    f.send_text(Message::AutoCShow, 2, "word");
    f.press(Message::NewLine);
    assert_eq!(f.text(), "word\nword");
    assert_eq!(f.send(Message::GetSelections, 0, 0), 2);
}

#[test]
fn an_application_may_take_selections_away_while_each_is_completed() {
    let f = Fixture::answered("wo\nwo", |base, scn| {
        if scn.nmhdr.code == Notification::Modified && scn.modification_type & 1 != 0 {
            send(base, Message::SetSel, 0, 0);
        }
    });
    f.send(Message::SetMultipleSelection, 1, 0);
    f.send(Message::SetSelection, 2, 2);
    f.send(Message::AddSelection, 5, 5);
    f.send(Message::AutoCSetMulti, 1, 0);
    f.send_text(Message::AutoCShow, 0, "x");
    f.press(Message::NewLine);
    assert_eq!(f.text(), "wox\nwo");
}

#[test]
fn an_application_may_cancel_or_replace_the_list_it_is_told_about() {
    let f = Fixture::answered("wo", |base, scn| {
        if scn.nmhdr.code == Notification::AutoCSelection {
            send(base, Message::AutoCCancel, 0, 0);
        }
    });
    f.send_text(Message::AutoCShow, 2, "word");
    f.press(Message::Tab);
    assert_eq!(f.text(), "wo");

    let f = Fixture::answered("wo", |base, scn| {
        if scn.nmhdr.code == Notification::AutoCSelectionChange {
            send_text(base, Message::UserListShow, 1, "other");
            send_text(base, Message::CallTipShow, 0, "tip");
            send_text(base, Message::AutoCShow, 0, "last");
        }
    });
    f.send_text(Message::AutoCShow, 0, "word work");
    f.press(Message::LineDown);
    assert_eq!(f.list.texts(), ["last"]);
}

#[test]
fn a_single_word_is_chosen_at_once() {
    let f = Fixture::new("wo");
    f.send(Message::AutoCSetChooseSingle, 1, 0);
    f.send_text(Message::AutoCShow, 2, "word?3");
    assert_eq!(f.text(), "word");
    assert!(!f.active());
    assert_eq!(f.take_notifications(), [(Notification::AutoCCompleted, "word".to_owned())]);

    // `std::out_of_range` in the original
    let text = CString::new("a").unwrap();
    // SAFETY: text with a NUL.
    let result = unsafe { f.base.wnd_proc(Message::AutoCShow, 3, text.as_ptr() as isize) };
    assert_eq!(result.unwrap_err().status(), Status::FAILURE);
    assert_eq!(f.text(), "word");
}

#[test]
fn a_failure_in_the_lists_own_window_is_a_status() {
    // The word starts before the document
    let f = Fixture::new("wo");
    f.send_text(Message::AutoCShow, 5, "word");
    f.list.selection.set(0);
    f.list.notify(ListBoxEventType::DoubleClick);
    assert_eq!(f.text(), "wo");
    assert_eq!(f.send(Message::GetStatus, 0, 0), Status::OUTSIDE_DOCUMENT.0 as isize);
}

#[test]
fn a_list_has_the_default_style_for_one_that_is_not_there() {
    let f = Fixture::new("");
    for style in [-1, 40, 100_000] {
        f.send(Message::AutoCSetStyle, style as usize, 0);
        assert_eq!(f.send(Message::AutoCGetStyle, 0, 0), style as isize);
        f.send_text(Message::AutoCShow, 0, "word");
        assert!(f.active());
    }
}

#[test]
fn a_tip_goes_with_the_keys_that_leave_it() {
    let f = Fixture::new("f(a");
    f.send(Message::GotoPos, 2, 0);
    f.send_text(Message::CallTipShow, 0, "f(int a)");
    assert_eq!(f.host.tips.get(), 1);
    assert_eq!(f.send(Message::CallTipPosStart, 0, 0), 2);
    f.press(Message::CharRight);
    f.press(Message::DeleteBack);
    assert_eq!(f.send(Message::CallTipActive, 0, 0), 1);
    f.press(Message::DeleteBack); // The bracket
    assert_eq!(f.send(Message::CallTipActive, 0, 0), 0);
    assert_eq!(f.text(), "f");

    f.send_text(Message::CallTipShow, 0, "f(int a)");
    f.send_text(Message::AutoCShow, 0, "one");
    assert_eq!(f.send(Message::CallTipActive, 0, 0), 0);
    f.send_text(Message::CallTipShow, 0, "f(int a)");
    assert!(!f.active());
    f.press(Message::LineUp);
    assert_eq!(f.send(Message::CallTipActive, 0, 0), 0);
    assert_eq!(f.host.commands.borrow().len(), 4);
}

#[test]
fn popups_without_a_window_have_nothing_to_measure_with() {
    let f = Fixture::with_window("text", 0);
    f.send_text(Message::CallTipShow, 0, "tip");
    assert_eq!(f.send(Message::CallTipActive, 0, 0), 0);
    f.send(Message::AutoCSetStyle, 5, 0);
    f.send_text(Message::AutoCShow, 0, "word");
    assert_eq!(f.list.texts(), ["word"]);
}

#[test]
fn the_menu_has_what_can_be_done() {
    let f = Fixture::new("text");
    f.send(Message::EmptyUndoBuffer, 0, 0);
    f.base.context_menu(Point::default()).unwrap();
    assert!(!f.menu.0.get());
    let enabled: Vec<_> = f.host.menu.take().into_iter().filter(|(_, cmd, enabled)| *cmd != 0 && *enabled).map(|(label, ..)| label).collect();
    assert_eq!(enabled, ["Paste", "Select All"]);

    f.base.command(IDCMD_SELECT_ALL).unwrap();
    f.base.command(IDCMD_CUT).unwrap();
    assert_eq!(f.text(), "");
    f.base.command(IDCMD_UNDO).unwrap();
    f.base.command(IDCMD_PASTE).unwrap();
    f.base.command(1234).unwrap();
    assert_eq!(f.text(), "text");

    f.send(Message::UsePopUp, 0, 0);
    f.base.context_menu(Point::default()).unwrap();
    assert!(f.host.menu.borrow().is_empty());
    assert!(!f.base.should_display_popup(Point::default()));
}

#[test]
fn text_that_is_null_is_empty() {
    let f = Fixture::new("text");
    for message in [
        Message::AutoCShow,
        Message::AutoCSelect,
        Message::AutoCStops,
        Message::AutoCSetFillUps,
        Message::UserListShow,
        Message::CallTipShow,
        Message::SetKeyWords,
        Message::SetProperty,
        Message::GetProperty,
        Message::PropertyType,
        Message::DescribeProperty,
        Message::SetIdentifiers,
        Message::RegisterRGBAImage,
    ] {
        for lexer in [ptr::null_mut(), CountingLexer::raw(&Counts::default())] {
            f.send(Message::SetILexer, 0, lexer as isize);
            f.send(message, 0, 0);
        }
    }
    assert_eq!(f.text(), "text");
}

// ---------------------------------------------------------------- lexers

type Action = Box<dyn Fn()>;

#[derive(Default, Clone)]
struct Counts {
    released: Rc<Cell<i32>>,
    ranges: Rc<RefCell<Vec<(usize, Position)>>>,
    folded: Rc<Cell<i32>>,
    /// While it is styling.
    inside: Rc<RefCell<Option<Action>>>,
}

struct CountingLexer(Counts);

impl CountingLexer {
    fn raw(counts: &Counts) -> *mut c_void {
        into_raw(Box::new(Self(counts.clone())))
    }
}

impl Drop for CountingLexer {
    fn drop(&mut self) {
        self.0.released.set(self.0.released.get() + 1);
    }
}

impl Lexer for CountingLexer {
    fn lex(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        self.0.ranges.borrow_mut().push((start, length));
        if let Some(inside) = &*self.0.inside.borrow() {
            inside();
        }
        let document = Document(document);
        document.start_styling(start as Position);
        document.set_style_for(length, 7);
    }
    fn fold(&mut self, _start: usize, _length: Position, _init_style: i32, _document: *mut IDocument) {
        self.0.folded.set(self.0.folded.get() + 1);
    }
    fn get_name(&mut self) -> *const c_char {
        c"counting".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        77
    }
}

#[test]
fn a_lexer_styles_what_the_editor_needs() {
    let f = Fixture::new("one\ntwo");
    let counts = Counts::default();
    f.send(Message::SetILexer, 0, CountingLexer::raw(&counts) as isize);
    assert_eq!(f.send(Message::GetLexer, 0, 0), 77);
    let mut name = [0xffu8; 9];
    assert_eq!(f.send(Message::GetLexerLanguage, 0, name.as_mut_ptr() as isize), 8);
    assert_eq!(&name, b"counting\0");
    f.send(Message::Colourise, 0, -1);
    assert_eq!(f.send(Message::GetStyleAt, 4, 0), 7);
    assert_eq!((counts.ranges.take(), counts.folded.get()), (vec![(0, 7)], 1));

    // The original passes these ranges to the lexer
    f.send(Message::Colourise, 2, 1000);
    f.send(Message::Colourise, 1000, 2000);
    f.send(Message::Colourise, (-5isize) as usize, 3);
    assert_eq!(counts.ranges.take(), [(2, 5), (0, 3)]);

    f.send(Message::SetILexer, 0, 0);
    assert_eq!(counts.released.get(), 1);
    assert_eq!(f.send(Message::GetLexer, 0, 0), 0);
}

#[test]
fn styling_for_the_editor_starts_with_a_line() {
    let f = Fixture::new("one\ntwo\nthree");
    let counts = Counts::default();
    f.send(Message::SetILexer, 0, CountingLexer::raw(&counts) as isize);
    f.send(Message::StartStyling, 6, 0);
    Editor::notify_style_to_needed(&f.base, 10);
    assert_eq!(counts.ranges.take(), [(4, 6)]);
}

#[test]
fn a_lexer_replaced_while_it_styles_is_released_after() {
    let f = Fixture::new("one\ntwo");
    let (first, second) = (Counts::default(), Counts::default());
    let lexer = CountingLexer::raw(&first);
    f.send(Message::SetILexer, 0, lexer as isize);
    let (base, first_released, second_counts) = (f.base.clone(), first.released.clone(), second.clone());
    first.inside.replace(Some(Box::new(move || {
        send(&base, Message::SetILexer, 0, CountingLexer::raw(&second_counts) as isize);
        assert_eq!(send(&base, Message::GetLexer, 0, 0), 77);
        assert_eq!(first_released.get(), 0);
    })));
    f.send(Message::Colourise, 0, -1);
    assert_eq!((first.released.get(), first.folded.get()), (1, 1));
    assert_eq!(second.released.get(), 0);
    f.send(Message::Colourise, 0, -1);
    assert_eq!((first.ranges.borrow().len(), second.ranges.borrow().len()), (1, 1));
    first.inside.replace(None);
}

#[test]
fn the_same_lexer_again_stays() {
    let f = Fixture::new("one");
    let counts = Counts::default();
    let lexer = CountingLexer::raw(&counts) as isize;
    f.send(Message::SetILexer, 0, lexer);
    f.send(Message::SetILexer, 0, lexer);
    assert_eq!(counts.released.get(), 0);
    drop(f);
    assert_eq!(counts.released.get(), 1);
}
