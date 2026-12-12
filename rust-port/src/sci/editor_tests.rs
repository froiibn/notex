// Unit tests for the Rust port of Scintilla's Editor.
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file describes the conditions under which this software
// may be distributed.
//
// The differential tests against the original C++ are in
// tests/sci_editor_oracle_reference.rs; these check behaviour that can be stated by hand,
// what an application may do from inside the editor, and the places where the original
// never ends or reads memory that is not its own and the port deliberately does not.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, CString};
use std::mem::size_of;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

use super::editor::{Editor, EditorHost, EditorResult, Message, NotificationData, RangeToFormatFull, SelectionText, TextRangeFull, TextToFindFull, TickReason};
use super::geometry::{PRectangle, Point};
use super::platform_window::{Cursor, Window};
use super::scintilla_types::{CharacterSource, Notification, Technology};
use super::surface::{set_platform, DefaultPlatform, Surface, WindowId};
use super::view_layer_tests::CallLog;
use super::{Line, Position};

/// A window of 300 by 200 pixels that ignores what it is told.
pub(super) struct FakeWindow(pub(super) WindowId);

impl Window for FakeWindow {
    fn get_id(&self) -> WindowId {
        self.0
    }
    fn assign(&self, _wid: WindowId) {}
    fn destroy(&self) {}
    fn get_client_position(&self) -> PRectangle {
        PRectangle::new(0.0, 0.0, 300.0, 200.0)
    }
    fn set_position_relative(&self, _rc: PRectangle, _relative_to: &dyn Window) {}
    fn show(&self, _show: bool) {}
    fn invalidate_all(&self) {}
    fn get_position(&self) -> PRectangle {
        self.get_client_position()
    }
    fn set_position(&self, _rc: PRectangle) {}
    fn invalidate_rectangle(&self, _rc: PRectangle) {}
    fn set_cursor(&self, _curs: Cursor) {}
    fn get_monitor_rect(&self, _pt: Point) -> PRectangle {
        self.get_client_position()
    }
}

type Answer = Box<dyn Fn(&Editor, &NotificationData)>;

/// The application and the platform: answers notifications with a function of the test.
#[derive(Default)]
struct FakeHost {
    answer: RefCell<Option<Answer>>,
    depth: Cell<i32>,
    notifications: RefCell<Vec<i32>>,
    clipboard: RefCell<SelectionText>,
    commands: Cell<usize>,
}

impl EditorHost for FakeHost {
    fn set_horizontal_scroll_pos(&self, _editor: &Editor) {}
    fn modify_scroll_bars(&self, _editor: &Editor, _n_max: Line, _n_page: Line) -> bool {
        true
    }
    fn copy(&self, editor: &Editor) {
        editor.copy_to_clipboard(&editor.copy_selection_range(false).unwrap_or_default());
    }
    fn paste(&self, _editor: &Editor) -> EditorResult {
        Ok(())
    }
    fn claim_selection(&self, _editor: &Editor) {}
    fn notify_change(&self, _editor: &Editor) {}
    fn notify_parent(&self, editor: &Editor, scn: NotificationData) {
        self.notifications.borrow_mut().push(scn.nmhdr.code.0);
        if self.depth.get() > 0 {
            return;
        }
        self.depth.set(1);
        if let Some(answer) = &*self.answer.borrow() {
            answer(editor, &scn);
        }
        self.depth.set(0);
    }
    fn copy_to_clipboard(&self, _editor: &Editor, selected_text: &SelectionText) {
        self.clipboard.replace(selected_text.clone());
    }
    fn set_mouse_capture(&self, _editor: &Editor, _on: bool) {}
    fn have_mouse_capture(&self, _editor: &Editor) -> bool {
        false
    }
    fn utf8_from_encoded(&self, _editor: &Editor, encoded: &[u8]) -> Vec<u8> {
        encoded.to_vec()
    }
    fn encoded_from_utf8(&self, _editor: &Editor, utf8: &[u8]) -> Vec<u8> {
        utf8.to_vec()
    }
    fn allocate_surface(&self, _editor: &Editor, _technology: Technology) -> Option<Box<dyn Surface>> {
        Some(Box::new(CallLog::default()))
    }
    fn def_wnd_proc(&self, _editor: &Editor, _message: Message, _w_param: usize, _l_param: isize) -> isize {
        0
    }
    fn valid_code_page(&self, _editor: &Editor, _code_page: i32) -> bool {
        true
    }
    fn key_command(&self, editor: &Editor, message: Message) -> EditorResult<i32> {
        self.commands.set(self.commands.get() + 1);
        if message == Message::Cancel {
            return Ok(42); // As `ScintillaBase` does while a list is shown
        }
        editor.base_key_command(message)
    }
}

struct Fixture {
    editor: Rc<Editor>,
    host: Rc<FakeHost>,
}

impl Fixture {
    fn new(text: &str) -> Self {
        set_platform(Arc::new(DefaultPlatform));
        let host = Rc::new(FakeHost::default());
        let window = |id: usize| Rc::new(FakeWindow(id as WindowId));
        let weak = Rc::downgrade(&host);
        let editor = Editor::new(window(1), window(0), weak);
        let fixture = Self { editor, host };
        fixture.send(Message::StyleClearAll, 0, 0);
        fixture.send(Message::SetCodePage, 65001, 0);
        fixture.send_text(Message::SetText, 0, text);
        fixture
    }

    fn answered(text: &str, answer: impl Fn(&Editor, &NotificationData) + 'static) -> Self {
        let fixture = Self::new(text);
        fixture.host.answer.replace(Some(Box::new(answer)));
        fixture
    }

    fn send(&self, message: Message, w_param: usize, l_param: isize) -> isize {
        send(&self.editor, message, w_param, l_param)
    }

    fn send_text(&self, message: Message, w_param: usize, text: &str) -> isize {
        let text = CString::new(text).unwrap();
        self.send(message, w_param, text.as_ptr() as isize)
    }

    fn text(&self) -> String {
        let length = self.send(Message::GetTextLength, 0, 0) as usize;
        let mut buffer = vec![0xffu8; length + 1];
        self.send(Message::GetText, length, buffer.as_mut_ptr() as isize);
        assert_eq!(buffer.pop(), Some(0));
        String::from_utf8(buffer).unwrap()
    }

    fn paint(&self) -> CallLog {
        let mut surface = CallLog::default();
        self.editor.paint(&mut surface, PRectangle::new(0.0, 0.0, 300.0, 200.0));
        surface
    }
}

fn send(editor: &Editor, message: Message, w_param: usize, l_param: isize) -> isize {
    // SAFETY: the tests pass live pointers for the messages that take them.
    unsafe { editor.wnd_proc(message, w_param, l_param) }.expect("no exception")
}

#[test]
fn structures_have_the_layout_of_scintilla_h() {
    // On 64-bit Windows. The differential tests read the original's structures with these.
    assert_eq!(size_of::<TextRangeFull>(), 24);
    assert_eq!(size_of::<TextToFindFull>(), 40);
    assert_eq!(size_of::<RangeToFormatFull>(), 64);
    assert_eq!(size_of::<NotificationData>(), 160);
}

#[test]
fn text_goes_in_and_out() {
    let f = Fixture::new("one\ntwo\nthree");
    assert_eq!(f.send(Message::GetLineCount, 0, 0), 3);
    f.send(Message::SetSel, 4, 7);
    f.send_text(Message::ReplaceSel, 0, "2");
    assert_eq!(f.text(), "one\n2\nthree");
    f.send(Message::Undo, 0, 0);
    assert_eq!(f.text(), "one\ntwo\nthree");
    assert_eq!(f.send(Message::GetText, 100, 0), 13);

    let mut buffer = [0x7fu8; 8];
    let range = TextRangeFull { chrg: super::edit_view::CharacterRangeFull { cp_min: 8, cp_max: -1 }, text: buffer.as_mut_ptr().cast::<c_char>() };
    assert_eq!(f.send(Message::GetTextRangeFull, 0, ptr::from_ref(&range) as isize), 5);
    assert_eq!(&buffer, b"three\0\x7f\x7f");

    f.send(Message::SetSel, 0, 3);
    f.send(Message::Copy, 0, 0);
    assert_eq!(f.host.clipboard.borrow().as_bytes(), b"one");
    f.send(Message::SetBufferedDraw, 0, 0); // Otherwise drawn on a pixmap of its own
    let painted = f.paint().texts;
    assert!(painted.iter().any(|text| text == b"two"), "{painted:?}");
}

#[test]
fn a_layer_above_overrides_functions_and_calls_the_editors() {
    let f = Fixture::new("abc");
    assert_eq!(f.send(Message::Cancel, 0, 0), 42);
    f.send(Message::CharRight, 0, 0);
    assert_eq!(f.send(Message::GetCurrentPos, 0, 0), 1);
    assert_eq!(f.host.commands.get(), 2);
}

#[test]
fn applications_answer_every_notification_with_messages() {
    let f = Fixture::answered("  first line\n\tsecond\n\n  third  \n", |editor, scn| {
        // A selection, settings that make styles invalid, styling, measuring and painting
        for (message, w, l) in [
            (Message::GetCurLine, 0, 0),
            (Message::StyleSetSize, 32, 9 + (scn.position % 3)),
            (Message::PointXFromPosition, 0, 3),
            (Message::StartStyling, 0, 0),
            (Message::SetStyling, 4, 1),
            (Message::SetWrapMode, 1, 0),
            (Message::LinesOnScreen, 0, 0),
            (Message::ScrollCaret, 0, 0),
            (Message::Colourise, 0, -1),
            (Message::GetTextLength, 0, 0),
        ] {
            send(editor, message, w, l);
        }
        if scn.nmhdr.code == Notification::CharAdded {
            send(editor, Message::SetSel, 1, 4);
            send(editor, Message::Clear, 0, 0);
            send(editor, Message::Undo, 0, 0);
        }
    });
    f.paint();
    for key in [Message::LineDown, Message::NewLine, Message::CharRightExtend, Message::SelectionDuplicate, Message::DeleteBack, Message::PageDown, Message::ParaDown, Message::Undo, Message::Redo] {
        f.send(key, 0, 0);
        f.editor.tick_for(TickReason::Caret);
        f.paint();
    }
    f.editor.insert_character("\u{e9}".as_bytes(), CharacterSource::DirectInput).unwrap();
    let pressed = Point::new(20.0, 15.0);
    f.editor.button_down_with_modifiers(pressed, 100, 0);
    f.editor.button_move_with_modifiers(Point::new(90.0, 40.0), 200, 0);
    f.editor.button_up_with_modifiers(Point::new(90.0, 40.0), 300, 0).unwrap();
    f.paint();
    let notifications = f.host.notifications.borrow();
    for code in [Notification::Modified, Notification::UpdateUI, Notification::CharAdded, Notification::Painted, Notification::StyleNeeded] {
        assert!(notifications.contains(&code.0), "{code:?}");
    }
}

#[test]
fn an_application_may_replace_the_document_that_is_changing() {
    let f = Fixture::answered("abc", |editor, scn| {
        if scn.nmhdr.code == Notification::Modified && scn.modification_type & 1 != 0 {
            send(editor, Message::SetDocPointer, 0, 0);
        }
    });
    f.send_text(Message::InsertText, 0, "x");
    assert_eq!(f.send(Message::GetTextLength, 0, 0), 0);
}

#[test]
fn an_application_may_destroy_the_window_from_a_notification() {
    let window = Rc::new(RefCell::new(None::<Fixture>));
    let inside = window.clone();
    let f = Fixture::answered("abc", move |_, scn| {
        if scn.nmhdr.code == Notification::Modified {
            // The host is still in use by the notification, as a window procedure is
            let fixture = inside.borrow_mut().take();
            drop(fixture.map(|fixture| fixture.editor));
        }
    });
    let (editor, host) = (Rc::downgrade(&f.editor), f.host.clone());
    window.replace(Some(f));
    let editor = editor.upgrade().unwrap();
    let text = CString::new("x").unwrap();
    send(&editor, Message::InsertText, 0, text.as_ptr() as isize);
    assert!(window.borrow().is_none());
    assert_eq!(Rc::strong_count(&editor), 1);
    // Without its owner the editor does nothing that needs one
    drop(host);
    send(&editor, Message::NewLine, 0, 0);
}

#[test]
fn endless_loops_of_the_original_end() {
    // No visible line to go to
    let f = Fixture::new("one\ntwo\n\nthree");
    f.send(Message::HideLines, 0, 0);
    f.send(Message::GotoPos, 4, 0);
    f.send(Message::ParaUp, 0, 0);
    f.send(Message::ParaUpExtend, 0, 0);

    // Line ends that do not change
    f.send(Message::SetReadOnly, 1, 0);
    f.send(Message::ConvertEOLs, 0, 0);
    f.send(Message::SetReadOnly, 0, 0);

    // Line ends that are wider than the width
    f.send(Message::SetViewEOL, 1, 0);
    f.send(Message::TargetWholeDocument, 0, 0);
    f.send(Message::LinesSplit, 1, 0);
    f.send(Message::SetViewEOL, 0, 0);

    // Nothing selected is found everywhere, but not again and again
    f.send(Message::SetMultipleSelection, 1, 0);
    f.send(Message::SetVirtualSpaceOptions, 3, 0);
    f.send(Message::SetSel, 4, 4);
    f.send(Message::SetSelectionNCaretVirtualSpace, 0, 5);
    f.send(Message::TargetWholeDocument, 0, 0);
    f.send(Message::MultipleSelectAddEach, 0, 0);

    // A rectangle next to a style without width
    f.send_text(Message::SetText, 0, "some words\na\nb");
    f.send(Message::StyleSetVisible, 0, 0);
    f.send(Message::SetSel, 9, 9);
    f.send_text(Message::ReplaceRectangular, 3, "x\ny");
    assert!(f.send(Message::GetTextLength, 0, 0) < 1000);
}

#[test]
fn changing_an_insertion_that_is_under_way() {
    let f = Fixture::answered("", |editor, scn| {
        if scn.modification_type & 0x10_0000 != 0 {
            send(editor, Message::ChangeInsertion, 3, c"two".as_ptr() as isize);
        } else if scn.modification_type & 0x400 != 0 {
            // The original goes on with the memory the first text was in
            send(editor, Message::ChangeInsertion, 20, c"a text that is longer".as_ptr() as isize);
        }
    });
    f.send_text(Message::InsertText, 0, "one");
    assert_eq!(f.text(), "two");
}

#[test]
fn clearing_a_document_that_is_changing() {
    let f = Fixture::answered("one\ntwo\nthree", |editor, scn| {
        if scn.nmhdr.code == Notification::Modified {
            send(editor, Message::ClearAll, 0, 0);
        }
    });
    f.send(Message::HideLines, 1, 1);
    f.send(Message::DeleteRange, 0, 1);
    assert_eq!(f.text(), "ne\ntwo\nthree");
    assert_eq!(f.send(Message::GetLineVisible, 1, 0), 0);
    f.send_text(Message::ToggleFoldShowText, 2, "folded");
    f.paint();
}

#[test]
fn indicators_of_a_document_made_read_only_before_a_deletion() {
    // The deletion is announced but not made, so the indicator ends before the text does
    let f = Fixture::answered("some text to delete", |editor, scn| {
        if scn.modification_type & 0x800 != 0 {
            send(editor, Message::SetReadOnly, 1, 0);
        }
    });
    f.send(Message::IndicatorFillRange, 0, 4);
    f.send(Message::DeleteRange, 5, 14);
    assert_eq!(f.send(Message::GetTextLength, 0, 0), 19);
    f.paint();
}

#[test]
fn words_before_a_position_behind_the_end_of_a_dbcs_document() {
    let f = Fixture::new("two words");
    f.send(Message::SetCodePage, 949, 0);
    f.send(Message::SetSelection, 12, 12);
    f.send(Message::WordLeft, 0, 0);
    assert_eq!(f.send(Message::GetCurrentPos, 0, 0), 4);
}

#[test]
fn numbers_of_things_that_do_not_exist() {
    let f = Fixture::new("some text");
    f.send(Message::SetMainSelection, 7, 0);
    assert_eq!(f.send(Message::GetMainSelection, 0, 0), 0);
    assert_eq!(f.send(Message::GetSelectionNCaret, 7, 0), f.send(Message::GetSelectionNCaret, 0, 0));
    assert_eq!(f.send_text(Message::TextWidth, 5000, "abc"), 1);
    f.send(Message::SetIndicatorCurrent, 60, 0);
    f.send(Message::IndicatorFillRange, 0, 4);
    f.paint();
    f.send_text(Message::SetSelectionSerialized, 0, "not a selection");
    assert_eq!(f.send(Message::GetSelections, 0, 0), 1);
    assert_eq!(f.send(Message::SetText, 0, 0), 0);
    assert_eq!(f.text(), "some text");
}

#[test]
fn typing_a_line_end_into_a_rectangle_after_a_style_changed() {
    // Updating the scroll bars prepares the styles, which selects the rectangle again
    // while its ranges are being typed into. The original writes to freed memory.
    let f = Fixture::new("");
    f.send(Message::SetMultipleSelection, 1, 0);
    f.send(Message::SetAdditionalSelectionTyping, 1, 0);
    f.send(Message::SetSelectionMode, 1, 0);
    f.send(Message::StyleSetSize, 32, 20);
    f.editor.insert_character(b"\n", CharacterSource::DirectInput).unwrap();
    assert_eq!(f.text(), "\n");
    for n in 0..f.send(Message::GetSelections, 0, 0) {
        let caret: Position = f.send(Message::GetSelectionNCaret, n as usize, 0);
        assert!((0..=1).contains(&caret));
    }
}
