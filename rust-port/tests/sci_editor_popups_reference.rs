//! The list box and the menu of the editor oracle (`sci_editor_oracle_reference.rs`) on the
//! port's side, and what it logs of `ScintillaBase`: the same as `OracleListBox`, `Menu`
//! and `LogPopups` in the harness.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::sci_view_oracle_reference::{font_id, l, lb, lcolour, li, ltext};
use super::{hash, lpoint, to_host, Call, PortWindow, WindowKind};
use crate::sci::geometry::{PRectangle, Point};
use crate::sci::platform_window::{Cursor, IListBoxDelegate, ListBox, ListBoxEvent, ListBoxEventType, ListOptions, PopUpMenu, Window};
use crate::sci::scintilla_base::ScintillaBase;
use crate::sci::scintilla_types::Technology;
use crate::sci::surface::{Font, WindowId};
use crate::sci::xpm::{RgbaImage, Xpm};

pub(super) struct PortListBox {
    number: usize,
    window: Rc<PortWindow>,
    line_height: Cell<i32>,
    visible_rows: Cell<i32>,
    delegate: RefCell<Option<Weak<dyn IListBoxDelegate>>>,
    pub items: RefCell<Vec<Vec<u8>>>,
    pub selection: Cell<i32>,
}

impl PortListBox {
    pub fn create(number: usize) -> Rc<Self> {
        Rc::new(Self {
            number,
            window: PortWindow::create(None),
            line_height: Cell::new(10),
            visible_rows: Cell::new(9),
            delegate: RefCell::default(),
            items: RefCell::default(),
            selection: Cell::new(-1),
        })
    }

    fn notify(&self, event: ListBoxEventType) {
        let delegate = self.delegate.borrow().as_ref().and_then(Weak::upgrade);
        if let Some(delegate) = delegate {
            delegate.list_notify(ListBoxEvent { event });
        }
    }

    pub fn double_click(&self) {
        self.notify(ListBoxEventType::DoubleClick);
    }
}

impl Window for PortListBox {
    fn get_id(&self) -> WindowId {
        self.window.get_id()
    }
    fn assign(&self, wid: WindowId) {
        self.window.assign(wid);
    }
    fn destroy(&self) {
        self.window.destroy();
    }
    fn get_client_position(&self) -> PRectangle {
        self.window.get_client_position()
    }
    fn set_position_relative(&self, rc: PRectangle, relative_to: &dyn Window) {
        self.window.set_position_relative(rc, relative_to);
    }
    fn show(&self, show: bool) {
        self.window.show(show);
    }
    fn invalidate_all(&self) {
        self.window.invalidate_all();
    }
    fn get_position(&self) -> PRectangle {
        self.window.get_position()
    }
    fn set_position(&self, rc: PRectangle) {
        self.window.set_position(rc);
    }
    fn invalidate_rectangle(&self, rc: PRectangle) {
        self.window.invalidate_rectangle(rc);
    }
    fn set_cursor(&self, curs: Cursor) {
        self.window.set_cursor(curs);
    }
    fn get_monitor_rect(&self, pt: Point) -> PRectangle {
        self.window.get_monitor_rect(pt)
    }
}

impl ListBox for PortListBox {
    fn set_font(&self, font: Option<&dyn Font>) {
        l(200.0);
        l(font_id(font));
    }
    fn create(&self, parent: &dyn Window, ctrl_id: i32, location: Point, line_height: i32, unicode_mode: bool, technology: Technology) {
        l(201.0);
        li(parent.get_id() as i64);
        li(ctrl_id.into());
        lpoint(location);
        li(line_height.into());
        lb(unicode_mode);
        li(technology.0.into());
        self.line_height.set(line_height);
        self.window.assign(WindowKind::List.window_of(self.number));
    }
    fn set_average_char_width(&self, width: i32) {
        l(202.0);
        li(width.into());
    }
    fn set_visible_rows(&self, rows: i32) {
        l(203.0);
        li(rows.into());
        self.visible_rows.set(rows);
    }
    fn get_visible_rows(&self) -> i32 {
        l(204.0);
        self.visible_rows.get()
    }
    fn get_desired_rect(&self) -> PRectangle {
        l(205.0);
        let items = self.items.borrow();
        let longest = items.iter().map(Vec::len).max().unwrap_or(0);
        let rows = (items.len() as i64).min(self.visible_rows.get().into());
        PRectangle::new(0.0, 0.0, 10.5 + 7.0 * longest as f64, 4.0 + (rows * i64::from(self.line_height.get())) as f64)
    }
    fn caret_from_edge(&self) -> i32 {
        l(206.0);
        7
    }
    fn clear(&self) {
        l(207.0);
        self.items.borrow_mut().clear();
        self.selection.set(-1);
    }
    fn length(&self) -> i32 {
        l(208.0);
        self.items.borrow().len() as i32
    }
    fn select(&self, n: i32) {
        l(209.0);
        li(n.into());
        self.selection.set(if usize::try_from(n).is_ok_and(|n| n < self.items.borrow().len()) { n } else { -1 });
        self.notify(ListBoxEventType::SelectionChange);
    }
    fn get_selection(&self) -> i32 {
        l(210.0);
        self.selection.get()
    }
    fn get_value(&self, n: i32) -> Vec<u8> {
        l(211.0);
        li(n.into());
        usize::try_from(n).ok().and_then(|n| self.items.borrow().get(n).cloned()).unwrap_or_default()
    }
    fn register_image(&self, image_type: i32, image: &Xpm) {
        l(212.0);
        li(image_type.into());
        li(image.get_width().into());
        li(image.get_height().into());
    }
    fn register_rgba_image(&self, image_type: i32, width: i32, height: i32, pixels_image: &[u8]) {
        l(213.0);
        li(image_type.into());
        li(width.into());
        li(height.into());
        let image = RgbaImage::new(width, height, 1.0, Some(pixels_image));
        li(image.pixels().len() as i64);
        li(hash(image.pixels()));
    }
    fn clear_registered_images(&self) {
        l(214.0);
    }
    fn set_delegate(&self, delegate: Option<Weak<dyn IListBoxDelegate>>) {
        l(215.0);
        lb(delegate.is_some());
        self.delegate.replace(delegate);
    }
    fn set_list(&self, list: &[u8], separator: u8, typesep: u8) {
        l(216.0);
        ltext(list);
        li((separator as i8).into());
        li((typesep as i8).into());
        // As in ListBoxX::SetList, the text ends at the last type separator.
        self.items.replace(list.split(|&ch| ch == separator).map(|item| item[..item.iter().rposition(|&ch| ch == typesep).unwrap_or(item.len())].to_vec()).collect());
        self.selection.set(-1);
    }
    fn set_options(&self, options: ListOptions) {
        l(217.0);
        for colour in [options.fore, options.back, options.fore_selected, options.back_selected] {
            lb(colour.is_some());
            if let Some(colour) = colour {
                lcolour(colour);
            }
        }
        li(options.options.0.into());
        l(options.image_scale.into());
    }
}

pub(super) struct PortMenu {
    number: usize,
    exists: Cell<bool>,
}

impl PortMenu {
    pub fn create(number: usize) -> Rc<Self> {
        Rc::new(Self { number, exists: Cell::new(false) })
    }

    /// `AddToPopUp` of the platform layer.
    pub fn add(&self, label: &str, cmd: i32, enabled: bool) {
        l(400.0);
        ltext(label.as_bytes());
        li(cmd.into());
        lb(enabled);
        lb(self.exists.get());
    }
}

impl PopUpMenu for PortMenu {
    fn create_pop_up(&self) {
        l(401.0);
        self.exists.set(true);
    }
    fn destroy(&self) {
        l(402.0);
        self.exists.set(false);
    }
    fn show(&self, pt: Point, _w: &dyn Window) {
        lpoint(pt);
        to_host(self.number, Call::MenuShow, &[], &[], None);
        self.destroy();
    }
}

/// As `LogPopups`.
pub(super) fn log_popups(base: &ScintillaBase, list: &PortListBox, menu: &PortMenu) {
    li(-7);
    li(base.display_popup_menu.get().0.into());
    lb(menu.exists.get());
    li(base.list_type().into());
    let [max_list_width, multi_auto_c_mode] = base.private_list_state();
    li(max_list_width.into());
    li(multi_auto_c_mode.into());
    li(base.vs().autoc_style.into());
    let ac = &base.ac;
    lb(ac.active());
    li((ac.get_separator() as i8).into());
    li((ac.get_typesep() as i8).into());
    lb(ac.ignore_case.get());
    lb(ac.choose_single.get());
    li(ac.options.get().0.into());
    l(ac.image_scale.get().into());
    li(ac.pos_start.get() as i64);
    li(ac.start_len.get() as i64);
    lb(ac.cancel_at_start_pos.get());
    lb(ac.auto_hide.get());
    lb(ac.drop_rest_of_word.get());
    li(ac.ignore_case_behaviour.get().0.into());
    li(ac.auto_sort.get().0.into());
    lb(list.created());
    li(list.items.borrow().len() as i64);
    li(list.selection.get().into());
    let ct = base.ct();
    lb(ct.in_call_tip_mode);
    lb(ct.w_call_tip.created());
    li(ct.pos_start_call_tip as i64);
    li(ct.click_place.into());
    li(ct.code_page.into());
    lb(ct.use_style_call_tip());
    lcolour(ct.colour_bg);
    lcolour(ct.colour_un_sel);
    lcolour(ct.colour_sel);
    let doc = base.doc();
    let lexer = doc.get_lex_interface();
    lb(lexer.is_some());
    lb(lexer.is_some_and(|lexer| lexer.use_container_lexing()));
}
