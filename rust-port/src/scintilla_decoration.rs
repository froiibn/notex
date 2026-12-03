// Sparse document indicator ownership and update policy.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};
use std::ptr;

#[repr(C)]
struct Entry {
    decoration: *mut c_void,
    indicator: c_int,
}

#[repr(C)]
struct Filled {
    position: isize,
    length: isize,
    changed: bool,
}

#[repr(C)]
struct Operations {
    create: unsafe extern "C-unwind" fn(c_int, isize) -> *mut c_void,
    release: unsafe extern "C-unwind" fn(*mut c_void),
    empty: unsafe extern "C-unwind" fn(*const c_void) -> bool,
    fill: unsafe extern "C-unwind" fn(*mut c_void, isize, c_int, isize) -> Filled,
    insert: unsafe extern "C-unwind" fn(*mut c_void, isize, isize),
    delete: unsafe extern "C-unwind" fn(*mut c_void, isize, isize),
    value: unsafe extern "C-unwind" fn(*const c_void, isize) -> c_int,
    start: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    end: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    view: unsafe extern "C-unwind" fn(*mut c_void, *const Entry, usize),
}

struct Decorations {
    entries: Vec<Entry>,
    current: *mut c_void,
    current_indicator: c_int,
    current_value: c_int,
    length: isize,
    clicked: bool,
    view: *mut c_void,
    ops: &'static Operations,
}

impl Decorations {
    fn index(&self, indicator: c_int) -> Result<usize, usize> {
        self.entries
            .binary_search_by_key(&indicator, |entry| entry.indicator)
    }

    fn get(&self, indicator: c_int) -> *mut c_void {
        self.index(indicator)
            .map_or(ptr::null_mut(), |index| self.entries[index].decoration)
    }

    fn refresh_view(&self) {
        unsafe { (self.ops.view)(self.view, self.entries.as_ptr(), self.entries.len()) };
    }

    fn remove(&mut self, mut predicate: impl FnMut(&Entry) -> bool) -> bool {
        let before = self.entries.len();
        let release = self.ops.release;
        self.entries.retain(|entry| {
            if !predicate(entry) {
                return true;
            }
            unsafe { release(entry.decoration) };
            false
        });
        before != self.entries.len()
    }

    fn invalidate(&mut self) {
        self.current = ptr::null_mut();
        self.refresh_view();
    }

    fn fill(&mut self, position: isize, value: c_int, length: isize) -> Filled {
        if self.current.is_null() {
            let indicator = self.current_indicator;
            match self.index(indicator) {
                Ok(index) => self.current = self.entries[index].decoration,
                Err(index) => {
                    self.entries.reserve(1);
                    let decoration = unsafe { (self.ops.create)(indicator, self.length) };
                    self.entries.insert(
                        index,
                        Entry {
                            decoration,
                            indicator,
                        },
                    );
                    self.refresh_view();
                    self.current = decoration;
                }
            }
        }
        let result = unsafe { (self.ops.fill)(self.current, position, value, length) };
        if unsafe { (self.ops.empty)(self.current) } {
            let indicator = self.current_indicator;
            self.remove(|entry| entry.indicator == indicator);
            self.invalidate();
        }
        result
    }

    fn insert(&mut self, position: isize, length: isize) {
        let at_end = position == self.length;
        self.length += length;
        for entry in &self.entries {
            unsafe {
                (self.ops.insert)(entry.decoration, position, length);
                if at_end {
                    (self.ops.fill)(entry.decoration, position, 0, length);
                }
            }
        }
    }

    fn delete(&mut self, position: isize, length: isize) {
        self.length -= length;
        for entry in &self.entries {
            unsafe { (self.ops.delete)(entry.decoration, position, length) };
        }
        let empty = self.ops.empty;
        let all = self.length == 0;
        if self.remove(|entry| all || unsafe { empty(entry.decoration) }) {
            self.invalidate();
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_create(
    view: *mut c_void,
    ops: &'static Operations,
) -> *mut Decorations {
    Box::into_raw(Box::new(Decorations {
        entries: Vec::new(),
        current: ptr::null_mut(),
        current_indicator: 0,
        current_value: 1,
        length: 0,
        clicked: false,
        view,
        ops,
    }))
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_release(state: *mut Decorations) {
    let mut state = unsafe { Box::from_raw(state) };
    state.remove(|_| true);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_set_indicator(
    state: *mut Decorations,
    indicator: c_int,
) {
    let state = unsafe { &mut *state };
    state.current_indicator = indicator;
    state.current = state.get(indicator);
    state.current_value = 1;
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_indicator(state: *const Decorations) -> c_int {
    unsafe { &*state }.current_indicator
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_set_current_value(
    state: *mut Decorations,
    value: c_int,
) {
    unsafe { &mut *state }.current_value = if value == 0 { 1 } else { value };
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_current_value(state: *const Decorations) -> c_int {
    unsafe { &*state }.current_value
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_fill(
    state: *mut Decorations,
    position: isize,
    value: c_int,
    length: isize,
) -> Filled {
    unsafe { &mut *state }.fill(position, value, length)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_insert(
    state: *mut Decorations,
    position: isize,
    length: isize,
) {
    unsafe { &mut *state }.insert(position, length);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_delete(
    state: *mut Decorations,
    position: isize,
    length: isize,
) {
    unsafe { &mut *state }.delete(position, length);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_delete_lexer(
    state: *mut Decorations,
    container: c_int,
) {
    let state = unsafe { &mut *state };
    state.remove(|entry| entry.indicator < container);
    state.invalidate();
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_mask(
    state: *const Decorations,
    position: isize,
    ime: c_int,
) -> c_int {
    let state = unsafe { &*state };
    let mut mask = 0u32;
    for entry in &state.entries {
        if (0..ime).contains(&entry.indicator)
            && unsafe { (state.ops.value)(entry.decoration, position) } != 0
        {
            mask |= 1 << entry.indicator;
        }
    }
    mask as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_value(
    state: *const Decorations,
    indicator: c_int,
    position: isize,
) -> c_int {
    let state = unsafe { &*state };
    let decoration = state.get(indicator);
    if decoration.is_null() {
        0
    } else {
        unsafe { (state.ops.value)(decoration, position) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_start(
    state: *const Decorations,
    indicator: c_int,
    position: isize,
) -> isize {
    let state = unsafe { &*state };
    let decoration = state.get(indicator);
    if decoration.is_null() {
        0
    } else {
        unsafe { (state.ops.start)(decoration, position) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_end(
    state: *const Decorations,
    indicator: c_int,
    position: isize,
) -> isize {
    let state = unsafe { &*state };
    let decoration = state.get(indicator);
    if decoration.is_null() {
        0
    } else {
        unsafe { (state.ops.end)(decoration, position) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_clicked(state: *const Decorations) -> bool {
    unsafe { &*state }.clicked
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_decoration_set_clicked(state: *mut Decorations, clicked: bool) {
    unsafe { &mut *state }.clicked = clicked;
}
