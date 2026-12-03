// Document-to-display-line policy for Scintilla folding and wrapping.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

#[repr(C)]
struct Operations {
    allocate: unsafe extern "C-unwind" fn() -> *mut c_void,
    release: unsafe extern "C-unwind" fn(*mut c_void),
    partitions: unsafe extern "C-unwind" fn(*const c_void) -> isize,
    display_position: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    display_partition: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    insert_partition: unsafe extern "C-unwind" fn(*mut c_void, isize, isize),
    delete_partition: unsafe extern "C-unwind" fn(*mut c_void, isize),
    shift_display: unsafe extern "C-unwind" fn(*mut c_void, isize, isize),
    insert_defaults: unsafe extern "C-unwind" fn(*mut c_void, isize),
    delete_defaults: unsafe extern "C-unwind" fn(*mut c_void, isize),
    visible: unsafe extern "C-unwind" fn(*const c_void, isize) -> bool,
    all_visible: unsafe extern "C-unwind" fn(*const c_void) -> bool,
    set_visible: unsafe extern "C-unwind" fn(*mut c_void, isize, isize, bool),
    expanded: unsafe extern "C-unwind" fn(*const c_void, isize) -> bool,
    set_expanded: unsafe extern "C-unwind" fn(*mut c_void, isize, bool),
    expand_all: unsafe extern "C-unwind" fn(*mut c_void) -> bool,
    expanded_end: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    height: unsafe extern "C-unwind" fn(*const c_void, isize) -> c_int,
    set_height: unsafe extern "C-unwind" fn(*mut c_void, isize, c_int),
    fold_text: unsafe extern "C-unwind" fn(*const c_void, isize) -> *const c_char,
    set_fold_text: unsafe extern "C-unwind" fn(*mut c_void, isize, *const c_char),
}

#[repr(C)]
struct State<'a> {
    simple_lines: isize,
    data: *mut c_void,
    ops: &'a Operations,
}

impl State<'_> {
    fn clear(&mut self) {
        if !self.data.is_null() {
            unsafe { (self.ops.release)(self.data) };
            self.data = ptr::null_mut();
        }
        self.simple_lines = 1;
    }

    fn ensure_data(&mut self) {
        if self.data.is_null() {
            self.data = unsafe { (self.ops.allocate)() };
            self.insert_lines(0, self.simple_lines);
        }
    }

    fn partitions(&self) -> isize {
        unsafe { (self.ops.partitions)(self.data) }
    }

    fn lines(&self) -> isize {
        if self.data.is_null() {
            self.simple_lines
        } else {
            self.partitions() - 1
        }
    }

    fn displayed(&self) -> isize {
        if self.data.is_null() {
            self.simple_lines
        } else {
            unsafe { (self.ops.display_position)(self.data, self.lines()) }
        }
    }

    fn display_from(&self, line: isize) -> isize {
        if self.data.is_null() {
            line.min(self.simple_lines)
        } else {
            unsafe { (self.ops.display_position)(self.data, line.min(self.partitions())) }
        }
    }

    fn doc_from(&self, line: isize) -> isize {
        if self.data.is_null() {
            line
        } else if line < 0 {
            0
        } else {
            unsafe { (self.ops.display_partition)(self.data, line.min(self.displayed())) }
        }
    }

    fn insert_lines(&mut self, line: isize, count: isize) {
        if self.data.is_null() {
            self.simple_lines += count;
            return;
        }
        for offset in 0..count {
            let line = line + offset;
            unsafe { (self.ops.insert_defaults)(self.data, line) };
            let display = self.display_from(line);
            unsafe {
                (self.ops.insert_partition)(self.data, line, display);
                (self.ops.shift_display)(self.data, line, 1);
            }
        }
    }

    fn delete_lines(&mut self, line: isize, count: isize) {
        if self.data.is_null() {
            self.simple_lines -= count;
            return;
        }
        for _ in 0..count {
            if self.visible(line) {
                let delta = -(self.height(line) as isize);
                unsafe { (self.ops.shift_display)(self.data, line, delta) };
            }
            unsafe {
                (self.ops.delete_partition)(self.data, line);
                (self.ops.delete_defaults)(self.data, line);
            }
        }
    }

    fn visible(&self, line: isize) -> bool {
        self.data.is_null()
            || line >= self.lines()
            || unsafe { (self.ops.visible)(self.data, line) }
    }

    fn set_visible(&mut self, start: isize, end: isize, visible: bool) -> bool {
        if self.data.is_null() && visible {
            return false;
        }
        self.ensure_data();
        if start < 0 || start > end || end >= self.lines() {
            return false;
        }
        let mut changed = false;
        for line in start..=end {
            if self.visible(line) != visible {
                changed = true;
                let height = self.height(line) as isize;
                let delta = if visible { height } else { -height };
                unsafe { (self.ops.shift_display)(self.data, line, delta) };
            }
        }
        if changed {
            unsafe { (self.ops.set_visible)(self.data, start, end - start + 1, visible) };
        }
        changed
    }

    fn hidden(&self) -> bool {
        !self.data.is_null() && !unsafe { (self.ops.all_visible)(self.data) }
    }

    fn fold_text(&self, line: isize) -> *const c_char {
        if self.data.is_null() {
            ptr::null()
        } else {
            unsafe { (self.ops.fold_text)(self.data, line) }
        }
    }

    unsafe fn set_fold_text(&mut self, line: isize, text: *const c_char) -> bool {
        self.ensure_data();
        let previous = self.fold_text(line);
        if !previous.is_null()
            && !text.is_null()
            && unsafe { CStr::from_ptr(previous) == CStr::from_ptr(text) }
        {
            return false;
        }
        unsafe { (self.ops.set_fold_text)(self.data, line, text) };
        true
    }

    fn expanded(&self, line: isize) -> bool {
        self.data.is_null() || unsafe { (self.ops.expanded)(self.data, line) }
    }

    fn set_expanded(&mut self, line: isize, expanded: bool) -> bool {
        if self.data.is_null() && expanded {
            return false;
        }
        self.ensure_data();
        if self.expanded(line) == expanded {
            return false;
        }
        unsafe { (self.ops.set_expanded)(self.data, line, expanded) };
        true
    }

    fn expand_all(&mut self) -> bool {
        !self.data.is_null() && unsafe { (self.ops.expand_all)(self.data) }
    }

    fn contracted_next(&self, line: isize) -> isize {
        if self.data.is_null() {
            return -1;
        }
        if !self.expanded(line) {
            return line;
        }
        let next = unsafe { (self.ops.expanded_end)(self.data, line) };
        if next < self.lines() { next } else { -1 }
    }

    fn height(&self, line: isize) -> c_int {
        if self.data.is_null() {
            1
        } else {
            unsafe { (self.ops.height)(self.data, line) }
        }
    }

    fn set_height(&mut self, line: isize, height: c_int) -> bool {
        if (self.data.is_null() && height == 1) || line >= self.lines() {
            return false;
        }
        self.ensure_data();
        let previous = self.height(line);
        if height == previous {
            return false;
        }
        if self.visible(line) {
            unsafe {
                (self.ops.shift_display)(self.data, line, height as isize - previous as isize)
            };
        }
        unsafe { (self.ops.set_height)(self.data, line, height) };
        true
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_clear(state: *mut State<'_>) {
    unsafe { &mut *state }.clear();
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_lines(state: *const State<'_>) -> isize {
    unsafe { &*state }.lines()
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_displayed(state: *const State<'_>) -> isize {
    unsafe { &*state }.displayed()
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_display_from(
    state: *const State<'_>,
    line: isize,
) -> isize {
    unsafe { &*state }.display_from(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_display_sub(
    state: *const State<'_>,
    line: isize,
    subline: isize,
) -> isize {
    let state = unsafe { &*state };
    state.display_from(line) + subline.min(state.height(line) as isize - 1)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_display_last(
    state: *const State<'_>,
    line: isize,
) -> isize {
    let state = unsafe { &*state };
    state.display_from(line) + state.height(line) as isize - 1
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_doc_from(
    state: *const State<'_>,
    line: isize,
) -> isize {
    unsafe { &*state }.doc_from(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_insert(
    state: *mut State<'_>,
    line: isize,
    count: isize,
) {
    unsafe { &mut *state }.insert_lines(line, count);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_delete(
    state: *mut State<'_>,
    line: isize,
    count: isize,
) {
    unsafe { &mut *state }.delete_lines(line, count);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_visible(
    state: *const State<'_>,
    line: isize,
) -> bool {
    unsafe { &*state }.visible(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_set_visible(
    state: *mut State<'_>,
    start: isize,
    end: isize,
    visible: bool,
) -> bool {
    unsafe { &mut *state }.set_visible(start, end, visible)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_hidden(state: *const State<'_>) -> bool {
    unsafe { &*state }.hidden()
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_fold_text(
    state: *const State<'_>,
    line: isize,
) -> *const c_char {
    unsafe { &*state }.fold_text(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_set_fold_text(
    state: *mut State<'_>,
    line: isize,
    text: *const c_char,
) -> bool {
    unsafe { (&mut *state).set_fold_text(line, text) }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_expanded(
    state: *const State<'_>,
    line: isize,
) -> bool {
    unsafe { &*state }.expanded(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_set_expanded(
    state: *mut State<'_>,
    line: isize,
    expanded: bool,
) -> bool {
    unsafe { &mut *state }.set_expanded(line, expanded)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_expand_all(state: *mut State<'_>) -> bool {
    unsafe { &mut *state }.expand_all()
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_next(state: *const State<'_>, line: isize) -> isize {
    unsafe { &*state }.contracted_next(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_height(
    state: *const State<'_>,
    line: isize,
) -> c_int {
    unsafe { &*state }.height(line)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_set_height(
    state: *mut State<'_>,
    line: isize,
    height: c_int,
) -> bool {
    unsafe { &mut *state }.set_height(line, height)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_contraction_show_all(state: *mut State<'_>) {
    let state = unsafe { &mut *state };
    let lines = state.lines();
    state.clear();
    state.simple_lines = lines;
}
