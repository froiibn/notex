//! Unit tests of the Win32 platform. They cover what the comparison with the original
//! (`tests/sci_platwin_oracle_reference.rs`) cannot: the answers where the original's
//! behaviour is undefined or where this port differs on purpose, and what a delegate may
//! do to the list box that calls it.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::{Rc, Weak};

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::HFONT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyCursor, DestroyWindow, GetClassNameW, GetWindow, IsMenu, IsWindow, SendMessageW, GW_CHILD, LB_GETCOUNT, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
};

use super::super::geometry::{PRectangle, Point};
use super::super::platform_window::{IListBoxDelegate, ListBox, ListBoxEvent, ListBoxEventType, Window};
use super::super::scintilla_types::{CharacterSet, Technology};
use super::super::surface::{Font, Surface};
use super::super::view_layer_tests::CallLog;
use super::bitmap::GdiBitMap;
use super::cursor::load_reverse_arrow_cursor;
use super::dpi::{dpi_for_window, get_device_scale_factor_when_gdi_scaling_active, set_functions, DpiFunctions};
use super::list_box::{LineToItem, ListBoxX, LIST_BOX_CLASS_NAME};
use super::test_support::{on_private_desktop, ParentWindow};
use super::text::{code_page_from_char_set, text_wide};
use super::window::{fit_to_work_area, Menu, Win32Window};
use super::scintilla_win::release_resources;
use super::{font_win, platform_finalise, platform_initialise, DcTarget, FontWin, MouseWheelDelta, PlatformFont, SurfaceFactory};

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT { left, top, right, bottom }
}

#[test]
fn items_are_split_into_text_and_image() {
    let items = |list: &[u8]| {
        let items = LineToItem::parse(list, b' ', b'?');
        (0..items.count() as usize).map(|i| items.get(i)).map(|(text, image)| (text.to_vec(), image)).collect::<Vec<_>>()
    };
    let item = |text: &str, image| (text.as_bytes().to_vec(), image);
    // An empty list still has one item, which is empty.
    assert_eq!(items(b""), [item("", -1)]);
    assert_eq!(items(b"one two?3 x?1?2 ?4"), [item("one", -1), item("two", 3), item("x?1", 2), item("", 4)]);
    assert_eq!(items(b"a?"), [item("a", 0)]);
    assert_eq!(items(b"a b\0c d"), [item("a", -1), item("b", -1)]);
    // Too large for an integer: undefined in the original
    assert_eq!(items(b"a?4294967297"), [item("a", 1)]);
    let items = LineToItem::parse(b"a", b' ', b'?');
    assert_eq!(items.get(1), (&b""[..], -1));
    assert_eq!(items.get(usize::MAX), (&b""[..], -1));
}

#[test]
fn rectangles_are_moved_inside_the_work_area() {
    let work = rect(10, 20, 110, 220);
    let moved = |left, top, right, bottom| {
        let rc = fit_to_work_area(PRectangle::from_ints(left, top, right, bottom), work);
        [rc.left, rc.top, rc.right, rc.bottom].map(|edge| edge as i32)
    };
    assert_eq!(moved(30, 40, 60, 80), [30, 40, 60, 80]);
    assert_eq!(moved(90, 200, 130, 260), [70, 160, 110, 220]);
    assert_eq!(moved(-50, -60, 0, 0), [10, 20, 60, 80]);
    // Larger than the area: left and top win.
    assert_eq!(moved(0, 0, 500, 500), [10, 20, 510, 520]);
    let rc = PRectangle::from_ints(1, 2, 3, 4);
    assert_eq!(fit_to_work_area(rc, RECT::default()), rc);
}

#[test]
fn wheel_movement_adds_up_to_steps() {
    let wheel = |delta: i16| WPARAM::from(delta as u16) << 16;
    let mut sum = MouseWheelDelta::default();
    assert!(!sum.accumulate(wheel(60)));
    assert!(sum.accumulate(wheel(60)));
    // Away from the user scrolls up.
    assert_eq!(sum.actions(), -1);
    assert!(sum.accumulate(wheel(-300)));
    assert_eq!(sum.actions(), 2);
    assert!(!sum.accumulate(wheel(-59)));
    assert!(sum.accumulate(wheel(-1)));
    assert_eq!(sum.actions(), 1);
}

#[test]
fn character_sets_and_texts_become_wide() {
    assert_eq!(code_page_from_char_set(CharacterSet::ShiftJis, 1252), 932);
    assert_eq!(code_page_from_char_set(CharacterSet::Hangul, 1252), 949);
    assert_eq!(code_page_from_char_set(CharacterSet::Ansi, 65001), 65001);
    assert_eq!(text_wide("가a".as_bytes(), 65001), [0xac00, 0x61]);
    assert_eq!(text_wide(b"", 65001), [0u16; 0]);
}

#[test]
fn bitmaps_that_cannot_be_made_are_not_valid() {
    let mut bm = GdiBitMap::default();
    for (width, height) in [(0, 5), (5, 0), (-3, 4), (i32::MAX, i32::MAX)] {
        bm.create(ptr::null_mut(), width, height);
        assert!(!bm.is_valid() && bm.pixels().is_null(), "{width} {height}");
        assert!(bm.extract().is_null());
    }
    bm.create(ptr::null_mut(), 3, -2);
    assert!(bm.is_valid());
    bm.release();
    assert!(!bm.is_valid() && bm.dc().is_null());
}

/// A font that is not one of the platform's.
struct ForeignFont;

impl Font for ForeignFont {}

struct TestFont;

impl Font for TestFont {}

impl FontWin for TestFont {
    fn h_font(&self) -> HFONT {
        ptr::null_mut()
    }
    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self)
    }
    fn get_character_set(&self) -> CharacterSet {
        CharacterSet::Hangul
    }
}

#[test]
fn only_fonts_of_the_platform_have_a_gdi_font() {
    assert!(font_win(None).is_none());
    assert!(font_win(Some(&ForeignFont)).is_none());
    let font = PlatformFont(Box::new(TestFont));
    assert_eq!(font_win(Some(&font)).unwrap().get_character_set(), CharacterSet::Hangul);
}

/// Without the functions of newer systems everything is at the system's DPI, unscaled.
#[test]
fn dpi_functions_may_be_missing() {
    let mut functions = DpiFunctions::NONE;
    functions.system_dpi = 120;
    set_functions(functions);
    assert_eq!(dpi_for_window(ptr::null_mut()), 120);
    assert_eq!(get_device_scale_factor_when_gdi_scaling_active(ptr::null_mut()), 1.0);
    set_functions(DpiFunctions::NONE);
}

struct Surfaces;

impl SurfaceFactory for Surfaces {
    fn allocate(&self, _technology: Technology) -> Box<dyn Surface> {
        Box::new(CallLog::default())
    }
    fn create_dc_target(&self, _dpi: f32) -> Option<Box<dyn DcTarget>> {
        None
    }
}

type Reaction = Box<dyn FnOnce(&ListBoxX)>;

/// Owns a list box as the editor does, and reacts to one notification.
struct Owner {
    parent: ParentWindow,
    list: RefCell<Option<Rc<ListBoxX>>>,
    events: RefCell<Vec<ListBoxEventType>>,
    reaction: Cell<Option<Reaction>>,
    /// Drop the list box at the next notification.
    drop_list: Cell<bool>,
}

impl IListBoxDelegate for Owner {
    fn list_notify(&self, event: ListBoxEvent) {
        self.events.borrow_mut().push(event.event);
        if let Some(reaction) = self.reaction.take() {
            let list = self.list.borrow().clone().unwrap();
            reaction(&list);
        }
        if self.drop_list.get() {
            *self.list.borrow_mut() = None;
        }
    }
}

impl Owner {
    /// Open a list of five items of a height.
    fn open(line_height: i32) -> Rc<Self> {
        let owner = Rc::new(Self {
            parent: ParentWindow::new(50, 60, 400, 300),
            list: RefCell::new(None),
            events: RefCell::default(),
            reaction: Cell::new(None),
            drop_list: Cell::new(false),
        });
        let list = Rc::new(ListBoxX::new(Rc::new(Surfaces)));
        list.set_delegate(Some(Rc::downgrade(&owner) as Weak<dyn IListBoxDelegate>));
        list.create(&Win32Window::new(owner.parent.0), 7, Point::new(10.0, 10.0), line_height, true, Technology::Default);
        assert!(list.created(), "create a list box: {}", std::io::Error::last_os_error());
        list.set_list(b"one two?1 three four five", b' ', b'?');
        list.set_position(PRectangle::new(100.0, 100.0, 300.0, 220.0));
        *owner.list.borrow_mut() = Some(list);
        owner
    }

    fn list(&self) -> Rc<ListBoxX> {
        self.list.borrow().clone().unwrap()
    }

    /// The popup and the system list box.
    fn windows(&self) -> (HWND, HWND) {
        let popup = self.list().get_id();
        (popup, unsafe { GetWindow(popup, GW_CHILD) })
    }
}

fn on_platform(test: impl FnOnce() + Send + 'static) {
    struct Finalise;
    impl Drop for Finalise {
        fn drop(&mut self) {
            platform_finalise(false);
        }
    }
    on_private_desktop(|| {
        release_resources(false); // What a test with a window of the application registered
        assert!(platform_initialise(unsafe { GetModuleHandleW(ptr::null()) }));
        // Also when the test fails, so that the next one can start.
        let _finalise = Finalise;
        test();
    });
}

/// A click on the second item.
fn click(hwnd: HWND, message: u32) {
    const POSITION: LPARAM = (25 << 16) | 20;
    unsafe { SendMessageW(hwnd, message, 1, POSITION) };
}

#[test]
fn a_list_box_tells_about_selections_and_double_clicks() {
    on_platform(|| {
        let owner = Owner::open(20);
        let (popup, inner) = owner.windows();
        let mut name = [0u16; 32];
        let length = unsafe { GetClassNameW(popup, name.as_mut_ptr(), name.len() as i32) };
        assert!((0..length as usize).all(|i| name[i] == unsafe { *LIST_BOX_CLASS_NAME.add(i) }));
        assert!(length > 0);

        let list = owner.list();
        list.select(3);
        assert_eq!((list.get_selection(), list.get_value(3)), (3, b"four".to_vec()));
        click(inner, WM_LBUTTONDOWN);
        assert_eq!(list.get_selection(), 1);
        click(inner, WM_LBUTTONDBLCLK);
        use ListBoxEventType::{DoubleClick, SelectionChange};
        assert_eq!(*owner.events.borrow(), [SelectionChange, SelectionChange, DoubleClick]);
        assert_eq!(list.get_value(-1), b"");
        assert_eq!(list.get_value(5), b"");

        list.destroy();
        assert!(!list.created());
        assert_eq!(unsafe { IsWindow(popup) }, 0);
        assert_eq!(list.get_position(), PRectangle::default());
        // The items are still there, the selection is not.
        assert_eq!((list.length(), list.get_selection()), (5, 0));
    });
}

/// The editor closes the list when an item is double clicked, and may do so on a
/// selection. All of it happens while the list box is still running its own code.
#[test]
fn a_delegate_may_end_or_change_the_list_box() {
    on_platform(|| {
        let reactions: [fn() -> Reaction; 5] = [
            || Box::new(|list| list.destroy()),
            || Box::new(|list| list.set_list(b"x", b' ', b'?')),
            || Box::new(|list| list.select(0)),
            || Box::new(|list| list.set_position(PRectangle::new(0.0, 0.0, 50.0, 50.0))),
            || {
                Box::new(|list| {
                    list.set_delegate(None);
                    list.clear();
                })
            },
        ];
        for reaction in reactions {
            for message in [0, WM_LBUTTONDOWN, WM_LBUTTONDBLCLK] {
                let owner = Owner::open(20);
                let (_, inner) = owner.windows();
                owner.reaction.set(Some(reaction()));
                if message == 0 {
                    owner.list().select(2);
                } else {
                    click(inner, message);
                }
                assert!(!owner.events.borrow().is_empty());
                owner.list().destroy();
            }
        }
    });
}

/// Nothing is left to call once the owner has let the list box go, even if its window is
/// still there.
#[test]
fn a_dropped_list_box_stops_answering() {
    on_platform(|| {
        for message in [WM_LBUTTONDOWN, WM_LBUTTONDBLCLK] {
            let owner = Owner::open(20);
            let (popup, inner) = owner.windows();
            owner.drop_list.set(true);
            click(inner, message);
            assert!(owner.list.borrow().is_none());
            let events = owner.events.borrow().len();
            assert_eq!(unsafe { IsWindow(popup) }, 1);
            click(inner, WM_LBUTTONDOWN);
            assert_eq!(owner.events.borrow().len(), events);
            assert_eq!(unsafe { SendMessageW(inner, LB_GETCOUNT, 0, 0) }, 0);
            assert_ne!(unsafe { DestroyWindow(popup) }, 0);
        }
    });
}

/// Undefined in the original, which divides by the height.
#[test]
fn a_line_height_of_zero_is_harmless() {
    on_platform(|| {
        let owner = Owner::open(0);
        owner.list().select(4);
        owner.list().set_position(PRectangle::new(0.0, 0.0, 90.0, 10.0));
        assert_eq!(owner.list().get_selection(), 4);
        owner.list().destroy();
    });
}

#[test]
fn the_class_is_registered_once() {
    on_platform(|| {
        assert!(!platform_initialise(unsafe { GetModuleHandleW(ptr::null()) }));
    });
}

#[test]
fn a_painter_may_draw_the_cursor() {
    let seen = Rc::new(Cell::new(None));
    let log = seen.clone();
    let cursor = load_reverse_arrow_cursor(
        96,
        Some(&move |helper, fill, stroke| {
            log.set(Some((helper.size(), helper.dc().is_null(), fill != stroke)));
            true
        }),
    );
    let (size, no_dc, two_colours) = seen.get().unwrap();
    assert!(size.0 >= 32 && size.1 >= 32 && !no_dc && two_colours);
    if !cursor.is_null() {
        unsafe { DestroyCursor(cursor) };
    }
}

#[test]
fn a_menu_that_is_never_shown_is_destroyed() {
    let menu = Menu::default();
    menu.create_pop_up();
    let mid = menu.get_id();
    assert_ne!(unsafe { IsMenu(mid) }, 0);
    drop(menu);
    assert_eq!(unsafe { IsMenu(mid) }, 0);
}

#[test]
fn list_boxes_leave_no_objects_behind() {
    on_platform(|| {
        let objects = || unsafe { [GR_GDIOBJECTS, GR_USEROBJECTS].map(|kind| GetGuiResources(GetCurrentProcess(), kind)) };
        let round = || {
            let owner = Owner::open(20);
            owner.list().show(true);
            owner.list().select(2);
            owner.list().destroy();
        };
        // The first windows make the system load what it keeps.
        (0..5).for_each(|_| round());
        let before = objects();
        (0..200).for_each(|_| round());
        assert_eq!(objects(), before);
    });
}
