// Rust port of Scintilla's AutoComplete.h and AutoComplete.cxx: the auto completion list
// box.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Splitting a list, comparing and joining its items and searching for a word are the
// product's existing Rust halves of the original (`crate::scintilla_autocomplete`); this
// file owns the state and the calls to the list box.
//
// A list box tells its owner about a selection before `select` returns, and the owner may
// answer by changing, closing or showing the list again. So all methods take `&self`, the
// state is in cells, and no borrow is alive across a call of the list box that is not a
// question about its items.
//
// Differences from the original:
// - The list box is passed in rather than allocated by a static platform function.
// - Items with equal words keep their order when a list is sorted. The original uses
//   `std::sort`, which does the same for short lists (16 items with libstdc++, 32 with
//   the Microsoft library) and leaves the order of longer ones to the library.
// - A separator of NUL separates nothing. The original reads beyond the end of the list
//   when it sorts with one.
// - A list box with more items than the last list had is searched as far as that list
//   went. The original reads beyond its sort matrix.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::geometry::Point;
use super::platform_window::{ListBox, ListOptions, Window};
use super::scintilla_types::{AutoCompleteOption, CaseInsensitiveBehaviour, Ordering, Technology};
use super::Position;
use crate::scintilla_autocomplete::{compare, items, notex_autocomplete_move, select_item, sorted_list, Matching};

/// The completion list: its settings, the words in it and the selected word.
pub struct AutoComplete {
    active: Cell<bool>,
    stop_chars: RefCell<Vec<u8>>,
    fill_up_chars: RefCell<Vec<u8>>,
    separator: Cell<u8>,
    typesep: Cell<u8>,
    /// The indices of the list box's items in alphabetical order.
    pub(crate) sort_matrix: RefCell<Vec<i32>>,

    pub ignore_case: Cell<bool>,
    pub choose_single: Cell<bool>,
    pub options: Cell<AutoCompleteOption>,
    pub image_scale: Cell<f32>,
    pub lb: Rc<dyn ListBox>,
    pub pos_start: Cell<Position>,
    pub start_len: Cell<Position>,
    /// Should autocompletion be cancelled if editor's currentPos <= startPos?
    pub cancel_at_start_pos: Cell<bool>,
    pub auto_hide: Cell<bool>,
    pub drop_rest_of_word: Cell<bool>,
    pub ignore_case_behaviour: Cell<CaseInsensitiveBehaviour>,
    pub width_lb_default: Cell<i32>,
    pub height_lb_default: Cell<i32>,
    /// `PreSorted`: assume the list is presorted; selection will fail if it is not
    /// alphabetical.
    /// `PerformSort`: sort the list alphabetically; start up performance cost for sorting.
    /// `Custom`: handle non-alphabetical entries; start up performance cost for generating
    /// a sorted lookup table.
    pub auto_sort: Cell<Ordering>,
}

impl AutoComplete {
    pub fn new(lb: Rc<dyn ListBox>) -> Self {
        Self {
            active: Cell::new(false),
            stop_chars: RefCell::default(),
            fill_up_chars: RefCell::default(),
            separator: Cell::new(b' '),
            typesep: Cell::new(b'?'),
            sort_matrix: RefCell::default(),
            ignore_case: Cell::new(false),
            choose_single: Cell::new(false),
            options: Cell::new(AutoCompleteOption::Normal),
            image_scale: Cell::new(1.0),
            lb,
            pos_start: Cell::new(0),
            start_len: Cell::new(0),
            cancel_at_start_pos: Cell::new(true),
            auto_hide: Cell::new(true),
            drop_rest_of_word: Cell::new(false),
            ignore_case_behaviour: Cell::new(CaseInsensitiveBehaviour::RespectCase),
            width_lb_default: Cell::new(100),
            height_lb_default: Cell::new(100),
            auto_sort: Cell::new(Ordering::PreSorted),
        }
    }

    /// Is the auto completion list displayed?
    pub fn active(&self) -> bool {
        self.active.get()
    }

    /// Display the auto completion list positioned to be near a character position.
    #[expect(clippy::too_many_arguments, reason = "the original signature")]
    pub fn start(
        &self,
        parent: &dyn Window,
        ctrl_id: i32,
        position: Position,
        location: Point,
        start_len: Position,
        line_height: i32,
        unicode_mode: bool,
        technology: Technology,
        list_options: ListOptions,
    ) {
        if self.active.get() {
            self.cancel();
        }
        self.lb.set_options(list_options);
        self.lb.create(parent, ctrl_id, location, line_height, unicode_mode, technology);
        self.lb.clear();
        self.active.set(true);
        self.start_len.set(start_len);
        self.pos_start.set(position);
    }

    /// The stop chars are characters which, when typed, cause the auto completion list to
    /// disappear.
    pub fn set_stop_chars(&self, stop_chars: &[u8]) {
        self.stop_chars.replace(stop_chars.to_vec());
    }

    pub fn is_stop_char(&self, ch: u8) -> bool {
        ch != 0 && self.stop_chars.borrow().contains(&ch)
    }

    /// The fillup chars are characters which, when typed, fill up the selected word.
    pub fn set_fill_up_chars(&self, fill_up_chars: &[u8]) {
        self.fill_up_chars.replace(fill_up_chars.to_vec());
    }

    pub fn is_fill_up_char(&self, ch: u8) -> bool {
        ch != 0 && self.fill_up_chars.borrow().contains(&ch)
    }

    /// The separator character is used when interpreting the list in `set_list`.
    pub fn set_separator(&self, separator: u8) {
        self.separator.set(separator);
    }

    pub fn get_separator(&self) -> u8 {
        self.separator.get()
    }

    /// The typesep character is used for separating the word from the type.
    pub fn set_typesep(&self, separator: u8) {
        self.typesep.set(separator);
    }

    pub fn get_typesep(&self) -> u8 {
        self.typesep.get()
    }

    /// The list string contains a sequence of words separated by the separator character.
    pub fn set_list(&self, list: &[u8]) {
        let (separator, typesep, auto_sort) = (self.separator.get(), self.typesep.get(), self.auto_sort.get());
        if auto_sort == Ordering::PreSorted {
            self.lb.set_list(list, separator, typesep);
            self.sort_matrix.replace((0..self.lb.length()).collect());
            return;
        }

        let items = items(list, separator, typesep);
        let mut sort_matrix: Vec<i32> = (0..items.len() as i32).collect();
        let ignore_case = self.ignore_case.get();
        sort_matrix.sort_by(|&a, &b| compare(items[a as usize].key(list), items[b as usize].key(list), ignore_case));
        if auto_sort == Ordering::Custom || sort_matrix.len() < 2 {
            self.sort_matrix.replace(sort_matrix);
            self.lb.set_list(list, separator, typesep);
            return;
        }
        let sorted = sorted_list(list, &items, &mut sort_matrix, separator);
        self.sort_matrix.replace(sort_matrix);
        self.lb.set_list(&sorted, separator, typesep);
    }

    /// The position of the currently selected list item.
    pub fn get_selection(&self) -> i32 {
        self.lb.get_selection()
    }

    /// The value of an item in the list.
    pub fn get_value(&self, item: i32) -> Vec<u8> {
        self.lb.get_value(item)
    }

    pub fn show(&self, show: bool) {
        self.lb.show(show);
        if show {
            self.lb.select(0);
        }
    }

    pub fn cancel(&self) {
        if self.lb.created() {
            self.lb.clear();
            self.lb.destroy();
            self.active.set(false);
        }
    }

    /// Move the current list element by delta, scrolling appropriately.
    pub fn move_by(&self, delta: i32) {
        let count = self.lb.length();
        let current = self.lb.get_selection();
        self.lb.select(notex_autocomplete_move(current, count, delta));
    }

    /// Select a list element that starts with word as the current element.
    pub fn select(&self, word: &[u8]) {
        let matching = Matching {
            custom_order: self.auto_sort.get() == Ordering::Custom,
            ignore_case: self.ignore_case.get(),
            respect_case: self.ignore_case_behaviour.get() == CaseInsensitiveBehaviour::RespectCase,
        };
        let found = {
            let sort_matrix = self.sort_matrix.borrow();
            let count = usize::try_from(self.lb.length()).unwrap_or(0).min(sort_matrix.len());
            select_item(word, &sort_matrix[..count], matching, |item| Some(self.lb.get_value(item)))
        };
        match found {
            Some(location) => self.lb.select(location),
            None if self.auto_hide.get() => self.cancel(),
            None => self.lb.select(-1),
        }
    }
}

impl Drop for AutoComplete {
    fn drop(&mut self) {
        self.lb.destroy();
    }
}
