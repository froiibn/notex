// Unit tests for the Rust port of Scintilla's completion list and call tip (stage 4e).
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file describes the conditions under which this software
// may be distributed.
//
// The differential tests against the original C++ are in
// tests/sci_popup_oracle_reference.rs; these check behaviour that can be stated by hand
// and the places where the port deliberately differs from the original.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::{Rc, Weak};

use super::auto_complete::AutoComplete;
use super::call_tip::CallTip;
use super::geometry::{ColourRGBA, PRectangle, Point};
use super::platform_window::{Cursor, IListBoxDelegate, ListBox, ListBoxEvent, ListBoxEventType, ListOptions, Window};
use super::scintilla_types::{AutoCompleteOption, CaseInsensitiveBehaviour, Ordering, Technology};
use super::surface::{Font, WindowId};
use super::view_layer_tests::CallLog;
use super::xpm::Xpm;

/// A window and list box kept in memory, parsing lists like the Win32 one.
pub(super) struct FakeList {
    wid: Cell<WindowId>,
    client: Cell<PRectangle>,
    items: RefCell<Vec<Vec<u8>>>,
    pub(super) selection: Cell<i32>,
    calls: RefCell<Vec<&'static str>>,
    delegate: RefCell<Option<Weak<dyn IListBoxDelegate>>>,
}

impl FakeList {
    pub(super) fn new() -> Rc<Self> {
        Rc::new(Self {
            wid: Cell::new(ptr::null_mut()),
            client: Cell::new(PRectangle::default()),
            items: RefCell::default(),
            selection: Cell::new(-1),
            calls: RefCell::default(),
            delegate: RefCell::new(None),
        })
    }
    fn log(&self, call: &'static str) {
        self.calls.borrow_mut().push(call);
    }
    pub(super) fn take_calls(&self) -> Vec<&'static str> {
        self.calls.take()
    }
    pub(super) fn texts(&self) -> Vec<String> {
        self.items.borrow().iter().map(|item| String::from_utf8(item.clone()).unwrap()).collect()
    }
    pub(super) fn selected(&self) -> String {
        String::from_utf8(self.get_value(self.selection.get())).unwrap()
    }
    pub(super) fn notify(&self, event: ListBoxEventType) {
        let delegate = self.delegate.borrow().as_ref().and_then(Weak::upgrade);
        if let Some(delegate) = delegate {
            delegate.list_notify(ListBoxEvent { event });
        }
    }
}

impl Window for FakeList {
    fn get_id(&self) -> WindowId {
        self.wid.get()
    }
    fn assign(&self, wid: WindowId) {
        self.wid.set(wid);
    }
    fn destroy(&self) {
        self.log("destroy");
        self.wid.set(ptr::null_mut());
    }
    fn get_client_position(&self) -> PRectangle {
        self.client.get()
    }
    fn set_position_relative(&self, _rc: PRectangle, _relative_to: &dyn Window) {
        self.log("set_position_relative");
    }
    fn show(&self, show: bool) {
        self.log(if show { "show" } else { "hide" });
    }
    fn invalidate_all(&self) {
        self.log("invalidate_all");
    }
    fn get_position(&self) -> PRectangle {
        unreachable!("a popup is not asked where it is")
    }
    fn set_position(&self, _rc: PRectangle) {
        unreachable!("the owner of the popup places it")
    }
    fn invalidate_rectangle(&self, _rc: PRectangle) {
        unreachable!("a popup is drawn as a whole")
    }
    fn set_cursor(&self, _curs: Cursor) {
        unreachable!("the owner of the popup sets the cursor")
    }
    fn get_monitor_rect(&self, _pt: Point) -> PRectangle {
        unreachable!("the owner of the popup places it")
    }
}

impl ListBox for FakeList {
    fn set_font(&self, _font: Option<&dyn Font>) {
        self.log("set_font");
    }
    fn create(&self, _parent: &dyn Window, _ctrl_id: i32, _location: Point, _line_height: i32, _unicode_mode: bool, _technology: Technology) {
        self.log("create");
        self.wid.set(ptr::dangling_mut());
    }
    fn set_average_char_width(&self, _width: i32) {}
    fn set_visible_rows(&self, _rows: i32) {}
    fn get_visible_rows(&self) -> i32 {
        9
    }
    fn get_desired_rect(&self) -> PRectangle {
        PRectangle::default()
    }
    fn caret_from_edge(&self) -> i32 {
        0
    }
    fn clear(&self) {
        self.log("clear");
        self.items.borrow_mut().clear();
        self.selection.set(-1);
    }
    fn length(&self) -> i32 {
        self.items.borrow().len() as i32
    }
    fn select(&self, n: i32) {
        self.log("select");
        self.selection.set(n);
        self.notify(ListBoxEventType::SelectionChange);
    }
    fn get_selection(&self) -> i32 {
        self.selection.get()
    }
    fn get_value(&self, n: i32) -> Vec<u8> {
        usize::try_from(n).ok().and_then(|n| self.items.borrow().get(n).cloned()).unwrap_or_default()
    }
    fn register_image(&self, _image_type: i32, _image: &Xpm) {}
    fn register_rgba_image(&self, _image_type: i32, _width: i32, _height: i32, _pixels_image: &[u8]) {}
    fn clear_registered_images(&self) {}
    fn set_delegate(&self, delegate: Option<Weak<dyn IListBoxDelegate>>) {
        *self.delegate.borrow_mut() = delegate;
    }
    fn set_list(&self, list: &[u8], separator: u8, typesep: u8) {
        self.log("set_list");
        *self.items.borrow_mut() = list
            .split(|&ch| ch == separator)
            .map(|item| item[..item.iter().rposition(|&ch| ch == typesep).unwrap_or(item.len())].to_vec())
            .collect();
        self.selection.set(-1);
    }
    fn set_options(&self, _options: ListOptions) {
        self.log("set_options");
    }
}

fn started() -> (AutoComplete, Rc<FakeList>) {
    let list = FakeList::new();
    let ac = AutoComplete::new(list.clone());
    ac.start(&*FakeList::new(), 1, 20, Point::new(5.0, 6.0), 3, 15, true, Technology::Default, ListOptions::default());
    (ac, list)
}

#[test]
fn completion_starts_with_the_documented_settings() {
    let list = FakeList::new();
    let ac = AutoComplete::new(list.clone());
    assert!(!ac.active());
    assert_eq!((ac.get_separator(), ac.get_typesep()), (b' ', b'?'));
    assert_eq!((ac.ignore_case.get(), ac.choose_single.get(), ac.cancel_at_start_pos.get(), ac.auto_hide.get(), ac.drop_rest_of_word.get()), (false, false, true, true, false));
    assert_eq!((ac.options.get(), ac.image_scale.get()), (AutoCompleteOption::Normal, 1.0));
    assert_eq!((ac.ignore_case_behaviour.get(), ac.auto_sort.get()), (CaseInsensitiveBehaviour::RespectCase, Ordering::PreSorted));
    assert_eq!((ac.width_lb_default.get(), ac.height_lb_default.get()), (100, 100));
    drop(ac);
    assert_eq!(list.take_calls(), ["destroy"]);
}

#[test]
fn completion_start_restarts_and_cancel_closes() {
    let (ac, list) = started();
    assert_eq!(list.take_calls(), ["set_options", "create", "clear"]);
    assert_eq!((ac.active(), ac.pos_start.get(), ac.start_len.get()), (true, 20, 3));
    ac.start(&*FakeList::new(), 1, 30, Point::default(), 0, 15, true, Technology::Default, ListOptions::default());
    assert_eq!(list.take_calls(), ["clear", "destroy", "set_options", "create", "clear"]);
    ac.show(true);
    ac.show(false);
    assert_eq!(list.take_calls(), ["show", "select", "hide"]);
    ac.cancel();
    assert_eq!(list.take_calls(), ["clear", "destroy"]);
    assert!(!ac.active());
    ac.cancel();
    assert!(list.take_calls().is_empty());
}

#[test]
fn completion_sorts_or_indexes_the_list() {
    let (ac, list) = started();
    ac.auto_sort.set(Ordering::PerformSort);
    ac.set_list(b"pear?2 fig apple?1 ");
    // The trailing separator makes an empty item, which sorts first.
    assert_eq!(list.texts(), ["", "apple", "fig", "pear"]);
    assert_eq!(*ac.sort_matrix.borrow(), [0, 1, 2, 3]);
    ac.auto_sort.set(Ordering::Custom);
    ac.set_list(b"pear?2 fig apple?1");
    assert_eq!(list.texts(), ["pear", "fig", "apple"]);
    assert_eq!(*ac.sort_matrix.borrow(), [2, 1, 0]);
    ac.set_separator(b'\n');
    ac.set_typesep(b'#');
    ac.auto_sort.set(Ordering::PreSorted);
    ac.set_list(b"b c?1\na#3");
    assert_eq!(list.texts(), ["b c?1", "a"]);
    ac.auto_sort.set(Ordering::PerformSort);
    ac.set_list(b"");
    assert_eq!(list.texts(), [""]);
}

#[test]
fn completion_selects_by_prefix_and_case() {
    let (ac, list) = started();
    ac.auto_sort.set(Ordering::PerformSort);
    ac.ignore_case.set(true);
    ac.set_list(b"foobar Foo fooBaz food FOO");
    ac.select(b"food");
    assert_eq!(list.selected(), "food");
    ac.select(b"FOO");
    assert_eq!(list.selected(), "FOO");
    ac.ignore_case_behaviour.set(CaseInsensitiveBehaviour::IgnoreCase);
    ac.select(b"foo");
    assert_eq!(list.selected(), "Foo");
    // In the list's own order the earliest item with the same case wins.
    ac.auto_sort.set(Ordering::Custom);
    ac.ignore_case.set(false);
    ac.set_list(b"zed foobar foo");
    ac.select(b"fo");
    assert_eq!(list.selected(), "foobar");
}

#[test]
fn completion_without_a_match_hides_or_deselects() {
    let (ac, list) = started();
    ac.set_list(b"alpha beta");
    ac.auto_hide.set(false);
    ac.select(b"gamma");
    assert_eq!(ac.get_selection(), -1);
    assert!(ac.active());
    ac.auto_hide.set(true);
    ac.select(b"gamma");
    assert!(!ac.active());
    assert!(!list.created());
}

#[test]
fn completion_moves_within_the_list() {
    let (ac, _list) = started();
    ac.set_list(b"a b c d");
    for (delta, expected) in [(1, 0), (2, 2), (9, 3), (-1, 2), (-9, 0), (i32::MIN, 0)] {
        ac.move_by(delta);
        assert_eq!(ac.get_selection(), expected, "moved by {delta}");
    }
    assert_eq!(ac.get_value(2), b"c");
    assert_eq!(ac.get_value(4), b"");
}

#[test]
fn completion_characters_exclude_nul() {
    let ac = AutoComplete::new(FakeList::new());
    ac.set_stop_chars(b"(\x81");
    ac.set_fill_up_chars(b".\xff");
    assert!(ac.is_stop_char(b'(') && ac.is_stop_char(0x81) && !ac.is_stop_char(b'.') && !ac.is_stop_char(0));
    assert!(ac.is_fill_up_char(b'.') && ac.is_fill_up_char(0xff) && !ac.is_fill_up_char(b'(') && !ac.is_fill_up_char(0));
}

#[test]
fn completion_keeps_equal_words_in_order() {
    // Where std::sort leaves the order to the library.
    let (ac, list) = started();
    ac.auto_sort.set(Ordering::PerformSort);
    ac.ignore_case.set(true);
    let words: Vec<String> = (0..60).map(|i| ["same", "Same", "SAME"][i % 3].to_owned()).collect();
    ac.set_list(words.join(" ").as_bytes());
    assert_eq!(list.texts(), words);
}

#[test]
fn completion_accepts_what_the_original_reads_out_of_bounds() {
    // A NUL separator, and a list box that holds more than the last list.
    let (ac, list) = started();
    ac.set_separator(0);
    ac.auto_sort.set(Ordering::PerformSort);
    ac.set_list(b"b a");
    assert_eq!(list.texts(), ["b a"]);
    list.items.borrow_mut().push(b"c".to_vec());
    ac.auto_hide.set(false);
    ac.select(b"c");
    assert_eq!(ac.get_selection(), -1);
}

#[test]
fn list_box_notifies_a_living_delegate() {
    struct Delegate(RefCell<Vec<ListBoxEvent>>);
    impl IListBoxDelegate for Delegate {
        fn list_notify(&self, event: ListBoxEvent) {
            self.0.borrow_mut().push(event);
        }
    }
    let (ac, _list) = started();
    ac.set_list(b"a b");
    let delegate = Rc::new(Delegate(RefCell::default()));
    let weak: Weak<dyn IListBoxDelegate> = Rc::downgrade(&delegate) as Weak<dyn IListBoxDelegate>;
    ac.lb.set_delegate(Some(weak));
    ac.move_by(1);
    assert_eq!(delegate.0.take(), [ListBoxEvent { event: ListBoxEventType::SelectionChange }]);
    drop(delegate);
    ac.move_by(1);
    assert_eq!(ac.get_selection(), 1);
}

fn tip() -> (CallTip, Rc<FakeList>, CallLog) {
    let window = FakeList::new();
    (CallTip::new(window.clone()), window, CallLog::default())
}

fn start(tip: &mut CallTip, surface: &mut CallLog, text: &[u8]) -> PRectangle {
    tip.call_tip_start(7, Point::new(100.0, 200.0), 18, text, 65001, surface, None)
}

#[test]
fn call_tip_is_sized_to_its_text_and_aligned_to_its_arrows() {
    let (mut tip, _window, mut surface) = tip();
    // 15 pixels a line less 1 of leading and 2 borders of 2; 10 pixels a byte and 2 insets.
    assert_eq!(start(&mut tip, &mut surface, b"abc\nabcde"), PRectangle::new(95.0, 219.0, 155.0, 252.0));
    assert_eq!((tip.in_call_tip_mode, tip.pos_start_call_tip, tip.code_page, tip.width_arrow), (true, 7, 65001, 13));
    tip.set_position(true);
    assert_eq!(start(&mut tip, &mut surface, b"abc"), PRectangle::new(95.0, 181.0, 135.0, 199.0));
    // Two arrows of 13 after the inset of 5.
    assert_eq!(start(&mut tip, &mut surface, b"\x01\x02abc").left, 100.0 - 31.0);
    // Nothing is drawn while measuring.
    assert!(surface.calls.is_empty());
}

#[test]
fn call_tip_expands_tabs_once_a_width_is_set() {
    let (mut tip, _window, mut surface) = tip();
    assert!(!tip.use_style_call_tip());
    assert_eq!(start(&mut tip, &mut surface, b"a\tb").width(), 40.0);
    tip.set_tab_size(50);
    assert!(tip.use_style_call_tip());
    assert_eq!(start(&mut tip, &mut surface, b"a\tb").width(), 70.0);
    assert_eq!(start(&mut tip, &mut surface, b"abcde\tb").width(), 120.0);
}

#[test]
fn call_tip_paints_highlight_arrows_and_border() {
    let (mut tip, window, mut surface) = tip();
    tip.paint_ct(&mut surface);
    assert!(surface.calls.is_empty());
    start(&mut tip, &mut surface, b"\x01f(a, b)\nnext");
    window.client.set(PRectangle::new(0.0, 0.0, 100.0, 40.0));
    tip.set_highlight(3, 10);
    tip.paint_ct(&mut surface);
    assert_eq!(surface.texts, [&b"f("[..], b"a, b)", b"n", b"ext"]);
    assert_eq!(surface.count("polygon"), 1);
    // Background, two for the arrow and four border edges.
    assert_eq!(surface.count("fill_rectangle"), 7);
}

#[test]
fn call_tip_click_finds_the_arrows() {
    let (mut tip, _window, mut surface) = tip();
    start(&mut tip, &mut surface, b"\x01\x02abc");
    for (x, place) in [(6.0, 1), (20.0, 2), (40.0, 0)] {
        tip.mouse_click(Point::new(x, 5.0));
        assert_eq!(tip.click_place, place, "at {x}");
    }
    // The shared edge belongs to the down arrow, which is tested last.
    tip.mouse_click(Point::new(18.0, 5.0));
    assert_eq!(tip.click_place, 2);
    start(&mut tip, &mut surface, b"abc");
    assert_eq!(tip.click_place, 0);
}

#[test]
fn call_tip_redraws_only_for_a_new_highlight() {
    let (mut tip, window, _surface) = tip();
    tip.set_highlight(2, 5);
    assert!(window.take_calls().is_empty());
    window.assign(ptr::dangling_mut());
    tip.set_highlight(2, 5);
    assert!(window.take_calls().is_empty());
    tip.set_highlight(5, 2);
    // Compared before the end is raised to the start, so asking again redraws again.
    tip.set_highlight(5, 2);
    assert_eq!(window.take_calls(), ["invalidate_all", "invalidate_all"]);
    assert_eq!((tip.highlight.start, tip.highlight.end), (5, 5));
    tip.in_call_tip_mode = true;
    let closed = tip.call_tip_cancel().expect("the window to destroy");
    assert!(!tip.in_call_tip_mode);
    assert!(window.take_calls().is_empty());
    closed.destroy();
    assert!(tip.call_tip_cancel().is_none());
}

#[test]
fn call_tip_colours() {
    let (mut tip, _window, _surface) = tip();
    assert_eq!((tip.colour_bg, tip.colour_un_sel), (ColourRGBA::rgb(255, 255, 255), ColourRGBA::rgb(128, 128, 128)));
    tip.set_fore_back(ColourRGBA::rgb(1, 2, 3), ColourRGBA::rgb(4, 5, 6));
    assert_eq!((tip.colour_bg, tip.colour_un_sel, tip.colour_sel), (ColourRGBA::rgb(4, 5, 6), ColourRGBA::rgb(1, 2, 3), ColourRGBA::rgb(0, 0, 128)));
}
