use super::{
    tests::{model, units, variants},
    *,
};

fn rich_edit() -> Preview {
    let mut preview = Preview::default();
    let owner = unsafe {
        CreateWindowExW(0, w!("STATIC"), null(), WS_POPUP, 0, 0, 800, 600, null_mut(), null_mut(), null_mut(), null())
    };
    preview.open(owner).unwrap();
    preview
}

#[test]
fn the_map_holds_the_text_of_the_control() {
    let preview = rich_edit();
    for source in variants() {
        let model = model(&source);
        stream(preview.hwnd(), &model.frame.rtf).unwrap();
        assert_eq!(units(&preview.view.text()), units(&model.frame.text), "{source:?}");
    }
}

/// A preview that edits the document of a real editor.
struct Desk {
    preview: Preview,
    editor: Editor,
}

impl Desk {
    fn new(text: &str) -> Self {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        let instance = unsafe { GetModuleHandleW(null()) };
        Editor::register_for_tests(instance).unwrap();
        let preview = rich_edit();
        let editor = Editor::create(unsafe { GetParent(preview.hwnd()) }, instance).unwrap();
        editor.set_eol_mode(if text.contains("\r\n") { 0 } else { 2 });
        send(editor.hwnd(), 2282, text.len(), text.as_ptr() as isize);
        send(editor.hwnd(), 2175, 0, 0);
        preview.set_editing(true);
        preview.layout(RECT { left: 0, top: 0, right: 700, bottom: 500 }, 96, true, false);
        let desk = Self { preview, editor };
        desk.update();
        assert!(desk.preview.live());
        desk
    }

    fn update(&self) {
        self.preview.mark_dirty();
        self.preview.update(1, None, &self.editor, crate::ui_design::palette(true, false)).unwrap();
    }

    fn caret(&self, at: usize) {
        self.preview.view.select(&(at..at));
        send(self.preview.hwnd(), WM_LBUTTONUP, 0, 0);
    }

    fn key(&self, key: u16) {
        send(self.preview.hwnd(), WM_KEYDOWN, key.into(), 0);
        self.check();
    }

    /// A key together with Ctrl, and Shift for a capital letter.
    fn control(&self, key: u8) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
        let mut state = [0_u8; 256];
        unsafe { GetKeyboardState(state.as_mut_ptr()) };
        let before = state;
        state[17] = 0x80;
        state[16] = if key.is_ascii_uppercase() { 0x80 } else { 0 };
        unsafe { SetKeyboardState(state.as_ptr()) };
        send(self.preview.hwnd(), WM_KEYDOWN, key.to_ascii_uppercase().into(), 0);
        unsafe { SetKeyboardState(before.as_ptr()) };
        self.check();
    }

    fn type_text(&self, text: &str) {
        for unit in text.encode_utf16() {
            send(self.preview.hwnd(), WM_CHAR, unit.into(), 0);
        }
        self.check();
    }

    /// What an input method does: it writes into the control itself.
    fn compose(&self, text: &str) {
        let window = self.preview.hwnd();
        self.preview.view.input(WM_IME_STARTCOMPOSITION, 0, 0);
        let text = wide(text);
        send(window, 0xc2, 0, text.as_ptr() as isize);
        self.preview.view.composing.set(false);
        self.preview.view.sync();
        self.check();
    }

    fn check(&self) {
        let page = self.preview.view.page.borrow();
        let model = &page.as_ref().unwrap().model;
        assert_eq!(model.source, self.editor.text().unwrap());
        assert_eq!(units(&self.preview.view.text()), units(&model.frame.text), "{:?}", model.source);
    }

    fn source(&self) -> String {
        self.editor.text().unwrap()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let owner = unsafe { GetParent(self.preview.hwnd()) };
        self.preview.close();
        unsafe { DestroyWindow(owner) };
    }
}

const BACK: u16 = 8;
const TAB: u16 = 9;
const ENTER: u16 = 13;

#[test]
fn keys_reach_the_source_and_one_undo_takes_a_word_back() {
    let desk = Desk::new("# Title\n\none **two** three\n\n- a\n- b\n");
    desk.caret(9);
    desk.type_text("x가😀");
    assert_eq!(desk.source(), "# Title\n\nonex가😀 **two** three\n\n- a\n- b\n");
    desk.preview.undo(false);
    desk.check();
    assert_eq!(desk.source(), "# Title\n\none **two** three\n\n- a\n- b\n");
    desk.preview.undo(true);
    desk.check();
    desk.preview.undo(false);
    desk.caret(9);
    desk.key(ENTER);
    assert_eq!(desk.source(), "# Title\n\none\n\n**two** three\n\n- a\n- b\n");
    desk.key(BACK);
    assert_eq!(desk.source(), "# Title\n\none**two** three\n\n- a\n- b\n");
    let end = desk.preview.view.text().len();
    desk.caret(end);
    desk.key(ENTER);
    desk.type_text("c");
    desk.key(TAB);
    assert!(desk.source().ends_with("- b\n  - c\n"), "{}", desk.source());
}

#[test]
fn an_input_method_writes_through() {
    let desk = Desk::new("**굵은** 글\r\n\r\n끝\r\n");
    desk.caret(2);
    desk.compose("한글");
    assert_eq!(desk.source(), "**굵은한글** 글\r\n\r\n끝\r\n");
    // In an empty paragraph, over a selection and at the end.
    desk.caret(6);
    desk.key(ENTER);
    desk.compose("새");
    assert_eq!(desk.source(), "**굵은한글** 글\r\n\r\n새\r\n\r\n끝\r\n");
    desk.preview.view.select(&(0..4));
    desk.compose("가");
    assert_eq!(desk.source(), "가 글\r\n\r\n새\r\n\r\n끝\r\n");
    let end = desk.preview.view.text().len();
    desk.caret(end);
    desk.compose("남");
    assert_eq!(desk.source(), "가 글\r\n\r\n새\r\n\r\n끝남\r\n");
}

#[test]
fn an_empty_paragraph_is_dropped_when_the_caret_leaves() {
    let desk = Desk::new("one\n\ntwo\n");
    desk.caret(3);
    desk.key(ENTER);
    assert_eq!(units(&desk.preview.view.text()), r"one\r\rtwo");
    desk.caret(7);
    assert_eq!(units(&desk.preview.view.text()), r"one\rtwo");
    assert_eq!(desk.preview.view.selected(), 6..6);
    assert_eq!(desk.source(), "one\n\ntwo\n");
}

#[test]
fn a_read_only_document_is_only_shown() {
    let desk = Desk::new("text\n");
    desk.editor.set_read_only(true);
    desk.update();
    assert!(!desk.preview.live());
    send(desk.preview.hwnd(), WM_CHAR, 'x' as usize, 0);
    assert_eq!(desk.source(), "text\n");
    assert_eq!(units(&desk.preview.view.text()), "text");
}

#[test]
fn styles_apply_to_the_word_and_to_new_text() {
    let desk = Desk::new("one two\n");
    desk.caret(5);
    assert!(desk.preview.run(FORMAT_BOLD));
    assert_eq!(desk.source(), "one **two**\n");
    desk.caret(7);
    assert!(desk.preview.run(FORMAT_ITALIC));
    desk.type_text("x");
    assert_eq!(desk.source(), "one **two*x***\n");
    let (_, url) = desk.preview.link().unwrap();
    assert!(url.is_empty());
    assert!(desk.preview.set_link(0..3, "https://a.b"));
    assert_eq!(desk.source(), "[one](https://a.b) **two*x***\n");
    desk.caret(1);
    assert_eq!(desk.preview.link().unwrap(), (0..3, "https://a.b".to_owned()));
    assert!(desk.preview.run(FIRST_STYLE + 2));
    assert_eq!(desk.source(), "## [one](https://a.b) **two*x***\n");
}

/// The processor time of this thread. A clock on the wall also counts the time that other
/// programs take, and fails on a busy computer.
fn thread_time() -> std::time::Duration {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::{GetCurrentThread, GetThreadTimes}};
    let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    assert_ne!(unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut ended, &mut kernel, &mut user) }, 0);
    let units = |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    std::time::Duration::from_nanos((units(kernel) + units(user)) * 100)
}

#[test]
fn a_large_document_stays_quick() {
    let text = "Some words with **bold** and [links](https://a.b) in a paragraph.\n\n- item one\n- item two\n\n".repeat(3000);
    let desk = Desk::new(&text);
    desk.caret(100_000);
    let time = |action: &dyn Fn()| {
        let start = thread_time();
        action();
        thread_time() - start
    };
    // Other programs only ever add time, so the best of three is the nearest to the real one.
    // Enter is measured once: the next one would find an empty paragraph.
    let typing = (0..3).map(|_| time(&|| desk.type_text("abcdefghij"))).min().unwrap() / 10;
    let split = time(&|| desk.key(ENTER));
    println!("{} KB: {typing:?} for a character, {split:?} for Enter", text.len() / 1024);
    assert!(typing.as_millis() < 150 && split.as_millis() < 1000);
}

#[test]
fn the_keys_of_the_source_editor_work_here_too() {
    let desk = Desk::new("one two\n");
    desk.caret(3);
    desk.type_text("x");
    desk.control(b'z');
    assert_eq!(desk.source(), "one two\n");
    assert_eq!(desk.preview.view.selected(), 3..3);
    desk.control(b'y');
    assert_eq!(desk.source(), "onex two\n");
    desk.control(b'z');
    desk.control(b'Z');
    assert_eq!(desk.source(), "onex two\n");
    // A format of the control that Markdown has not.
    desk.control(b'e');
    assert_eq!(desk.source(), "onex two\n");
}

#[test]
fn a_change_of_the_source_keeps_the_caret_in_its_text() {
    let desk = Desk::new("first\n\nsecond\n");
    desk.caret(9);
    send(desk.editor.hwnd(), 2003, 0, c"new\n\n".as_ptr() as isize);
    desk.type_text("x");
    assert_eq!(desk.source(), "new\n\nfirst\n\nsecxond\n");
    send(desk.editor.hwnd(), 2003, 0, c"a".as_ptr() as isize);
    desk.update();
    desk.type_text("y");
    assert_eq!(desk.source(), "anew\n\nfirst\n\nsecxyond\n");
}
