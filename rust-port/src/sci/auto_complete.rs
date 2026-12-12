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
// Differences from the original:
// - The list box is passed in rather than allocated by a static platform function.
// - Items with equal words keep their order when a list is sorted. The original uses
//   `std::sort`, which does the same for short lists (16 items with libstdc++, 32 with
//   the Microsoft library) and leaves the order of longer ones to the library.
// - A separator of NUL separates nothing. The original reads beyond the end of the list
//   when it sorts with one.
// - A list box with more items than the last list had is searched as far as that list
//   went. The original reads beyond its sort matrix.

use std::rc::Rc;

use super::geometry::Point;
use super::platform_window::{ListBox, ListOptions, Window};
use super::scintilla_types::{AutoCompleteOption, CaseInsensitiveBehaviour, Ordering, Technology};
use super::Position;
use crate::scintilla_autocomplete::{compare, items, notex_autocomplete_move, select_item, sorted_list, Matching};

/// The completion list: its settings, the words in it and the selected word.
pub struct AutoComplete {
    active: bool,
    stop_chars: Vec<u8>,
    fill_up_chars: Vec<u8>,
    separator: u8,
    typesep: u8,
    /// The indices of the list box's items in alphabetical order.
    pub(crate) sort_matrix: Vec<i32>,

    pub ignore_case: bool,
    pub choose_single: bool,
    pub options: AutoCompleteOption,
    pub image_scale: f32,
    pub lb: Rc<dyn ListBox>,
    pub pos_start: Position,
    pub start_len: Position,
    /// Should autocompletion be cancelled if editor's currentPos <= startPos?
    pub cancel_at_start_pos: bool,
    pub auto_hide: bool,
    pub drop_rest_of_word: bool,
    pub ignore_case_behaviour: CaseInsensitiveBehaviour,
    pub width_lb_default: i32,
    pub height_lb_default: i32,
    /// `PreSorted`: assume the list is presorted; selection will fail if it is not
    /// alphabetical.
    /// `PerformSort`: sort the list alphabetically; start up performance cost for sorting.
    /// `Custom`: handle non-alphabetical entries; start up performance cost for generating
    /// a sorted lookup table.
    pub auto_sort: Ordering,
}

impl AutoComplete {
    pub fn new(lb: Rc<dyn ListBox>) -> Self {
        Self {
            active: false,
            stop_chars: Vec::new(),
            fill_up_chars: Vec::new(),
            separator: b' ',
            typesep: b'?',
            sort_matrix: Vec::new(),
            ignore_case: false,
            choose_single: false,
            options: AutoCompleteOption::Normal,
            image_scale: 1.0,
            lb,
            pos_start: 0,
            start_len: 0,
            cancel_at_start_pos: true,
            auto_hide: true,
            drop_rest_of_word: false,
            ignore_case_behaviour: CaseInsensitiveBehaviour::RespectCase,
            width_lb_default: 100,
            height_lb_default: 100,
            auto_sort: Ordering::PreSorted,
        }
    }

    /// Is the auto completion list displayed?
    pub fn active(&self) -> bool {
        self.active
    }

    /// Display the auto completion list positioned to be near a character position.
    #[expect(clippy::too_many_arguments, reason = "the original signature")]
    pub fn start(
        &mut self,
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
        if self.active {
            self.cancel();
        }
        self.lb.set_options(list_options);
        self.lb.create(parent, ctrl_id, location, line_height, unicode_mode, technology);
        self.lb.clear();
        self.active = true;
        self.start_len = start_len;
        self.pos_start = position;
    }

    /// The stop chars are characters which, when typed, cause the auto completion list to
    /// disappear.
    pub fn set_stop_chars(&mut self, stop_chars: &[u8]) {
        self.stop_chars = stop_chars.to_vec();
    }

    pub fn is_stop_char(&self, ch: u8) -> bool {
        ch != 0 && self.stop_chars.contains(&ch)
    }

    /// The fillup chars are characters which, when typed, fill up the selected word.
    pub fn set_fill_up_chars(&mut self, fill_up_chars: &[u8]) {
        self.fill_up_chars = fill_up_chars.to_vec();
    }

    pub fn is_fill_up_char(&self, ch: u8) -> bool {
        ch != 0 && self.fill_up_chars.contains(&ch)
    }

    /// The separator character is used when interpreting the list in `set_list`.
    pub fn set_separator(&mut self, separator: u8) {
        self.separator = separator;
    }

    pub fn get_separator(&self) -> u8 {
        self.separator
    }

    /// The typesep character is used for separating the word from the type.
    pub fn set_typesep(&mut self, separator: u8) {
        self.typesep = separator;
    }

    pub fn get_typesep(&self) -> u8 {
        self.typesep
    }

    /// The list string contains a sequence of words separated by the separator character.
    pub fn set_list(&mut self, list: &[u8]) {
        if self.auto_sort == Ordering::PreSorted {
            self.lb.set_list(list, self.separator, self.typesep);
            self.sort_matrix = (0..self.lb.length()).collect();
            return;
        }

        let items = items(list, self.separator, self.typesep);
        self.sort_matrix = (0..items.len() as i32).collect();
        self.sort_matrix.sort_by(|&a, &b| compare(items[a as usize].key(list), items[b as usize].key(list), self.ignore_case));
        if self.auto_sort == Ordering::Custom || self.sort_matrix.len() < 2 {
            self.lb.set_list(list, self.separator, self.typesep);
            return;
        }
        let sorted = sorted_list(list, &items, &mut self.sort_matrix, self.separator);
        self.lb.set_list(&sorted, self.separator, self.typesep);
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

    pub fn cancel(&mut self) {
        if self.lb.created() {
            self.lb.clear();
            self.lb.destroy();
            self.active = false;
        }
    }

    /// Move the current list element by delta, scrolling appropriately.
    pub fn move_by(&self, delta: i32) {
        let count = self.lb.length();
        let current = self.lb.get_selection();
        self.lb.select(notex_autocomplete_move(current, count, delta));
    }

    /// Select a list element that starts with word as the current element.
    pub fn select(&mut self, word: &[u8]) {
        let count = usize::try_from(self.lb.length()).unwrap_or(0).min(self.sort_matrix.len());
        let matching = Matching {
            custom_order: self.auto_sort == Ordering::Custom,
            ignore_case: self.ignore_case,
            respect_case: self.ignore_case_behaviour == CaseInsensitiveBehaviour::RespectCase,
        };
        match select_item(word, &self.sort_matrix[..count], matching, |item| Some(self.lb.get_value(item))) {
            Some(location) => self.lb.select(location),
            None if self.auto_hide => self.cancel(),
            None => self.lb.select(-1),
        }
    }
}

impl Drop for AutoComplete {
    fn drop(&mut self) {
        self.lb.destroy();
    }
}
