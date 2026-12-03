// Sparse style editing for Scintilla's native partition and gap-vector stores.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

#[repr(C)]
struct Operations {
    runs: unsafe extern "C-unwind" fn(*const c_void) -> isize,
    partition_from: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    position: unsafe extern "C-unwind" fn(*const c_void, isize) -> isize,
    style_count: unsafe extern "C-unwind" fn(*const c_void) -> isize,
    style: unsafe extern "C-unwind" fn(*const c_void, isize) -> c_int,
    insert: unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, isize, isize, c_int),
    insert_pair:
        unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, isize, isize, isize, c_int, c_int),
    remove: unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, isize),
    shift: unsafe extern "C-unwind" fn(*mut c_void, isize, isize),
    set_style: unsafe extern "C-unwind" fn(*mut c_void, isize, c_int),
}

#[repr(C)]
struct Store<'a> {
    starts: *mut c_void,
    styles: *mut c_void,
    ops: &'a Operations,
}

impl Store<'_> {
    fn runs(&self) -> isize {
        unsafe { (self.ops.runs)(self.starts) }
    }

    fn partition_from(&self, pos: isize) -> isize {
        unsafe { (self.ops.partition_from)(self.starts, pos) }
    }

    fn position(&self, run: isize) -> isize {
        unsafe { (self.ops.position)(self.starts, run) }
    }

    fn style_count(&self) -> isize {
        unsafe { (self.ops.style_count)(self.styles) }
    }

    fn style(&self, run: isize) -> c_int {
        unsafe { (self.ops.style)(self.styles, run) }
    }

    fn insert(&mut self, run: isize, pos: isize, value: c_int) {
        unsafe { (self.ops.insert)(self.starts, self.styles, run, pos, value) }
    }

    fn insert_pair(&mut self, run: isize, range: [isize; 2], styles: [c_int; 2]) {
        unsafe {
            (self.ops.insert_pair)(
                self.starts,
                self.styles,
                run,
                range[0],
                range[1],
                styles[0],
                styles[1],
            )
        }
    }

    fn remove(&mut self, run: isize) {
        unsafe { (self.ops.remove)(self.starts, self.styles, run) }
    }

    fn shift(&mut self, run: isize, delta: isize) {
        unsafe { (self.ops.shift)(self.starts, run, delta) }
    }

    fn set_style(&mut self, run: isize, value: c_int) {
        unsafe { (self.ops.set_style)(self.styles, run, value) }
    }

    fn length(&self) -> isize {
        self.position(self.runs())
    }

    fn first_run(&self, pos: isize) -> isize {
        let mut run = self.partition_from(pos);
        while run > 0 && pos == self.position(run - 1) {
            run -= 1;
        }
        run
    }

    fn split(&mut self, pos: isize) -> isize {
        let run = self.first_run(pos);
        if self.position(run) >= pos {
            return run;
        }
        let value = self.style(self.partition_from(pos));
        self.insert(run + 1, pos, value);
        run + 1
    }

    fn remove_empty(&mut self, run: isize) {
        let count = self.runs();
        if run < count && count > 1 && self.position(run) == self.position(run + 1) {
            self.remove(run);
        }
    }

    fn merge_previous(&mut self, run: isize) {
        if run > 0 && run < self.runs() && self.style(run - 1) == self.style(run) {
            self.remove(run);
        }
    }

    fn fill(&mut self, mut pos: isize, value: c_int, length: isize) -> Option<(isize, isize)> {
        let mut end = pos.checked_add(length)?;
        if length <= 0 || end > self.length() {
            return None;
        }
        let mut run_end = self.first_run(end);
        let end_value = self.style(run_end);
        if end_value == value {
            end = self.position(run_end);
            if pos >= end {
                return None;
            }
        } else {
            if pos > self.position(run_end) && end < self.position(run_end + 1) {
                self.insert_pair(run_end + 1, [pos, end], [value, end_value]);
                return Some((pos, length));
            }
            run_end = self.split(end);
        }
        let mut run_start = self.first_run(pos);
        if self.style(run_start) == value {
            run_start += 1;
            pos = self.position(run_start);
        } else if self.position(run_start) < pos {
            run_start = self.split(pos);
            run_end += 1;
        }
        if run_start >= run_end {
            return None;
        }
        self.set_style(run_start, value);
        for _ in run_start + 1..run_end {
            self.remove(run_start + 1);
        }
        self.merge_previous(self.first_run(end));
        self.merge_previous(run_start);
        self.remove_empty(self.first_run(end));
        Some((pos, end - pos))
    }

    fn insert_space(&mut self, pos: isize, length: isize) {
        let run = self.first_run(pos);
        if self.position(run) != pos {
            self.shift(run, length);
            return;
        }
        let style = self.style(self.partition_from(pos));
        if style == 0 {
            self.shift(run, length);
        } else if run == 0 {
            self.set_style(0, 0);
            self.insert(1, 0, style);
            self.shift(0, length);
        } else {
            self.shift(run - 1, length);
        }
    }

    fn delete(&mut self, pos: isize, length: isize) {
        let end = pos + length;
        let mut first = self.first_run(pos);
        let mut last = self.first_run(end);
        if first == last {
            self.shift(first, -length);
            self.remove_empty(first);
        } else {
            first = self.split(pos);
            last = self.split(end);
            self.shift(first, -length);
            for _ in first..last {
                self.remove(first);
            }
            self.remove_empty(first);
            self.merge_previous(first);
        }
    }

    fn check(&self) -> c_int {
        if self.length() < 0 {
            return 1;
        }
        let count = self.runs();
        if count < 1 {
            return 2;
        }
        if count != self.style_count() - 1 {
            return 3;
        }
        let mut start = 0;
        let length = self.length();
        while start < length {
            let end = self.position(self.partition_from(start) + 1);
            if start >= end {
                return 4;
            }
            start = end;
        }
        if self.style(count) != 0 {
            return 5;
        }
        for run in 1..count {
            if self.style(run) == self.style(run - 1) {
                return 6;
            }
        }
        0
    }
}

#[repr(C)]
struct Fill {
    pos: isize,
    length: isize,
    changed: bool,
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_first(
    store: *const Store<'_>,
    pos: isize,
) -> isize {
    unsafe { &*store }.first_run(pos)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_split(store: *mut Store<'_>, pos: isize) -> isize {
    unsafe { &mut *store }.split(pos)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_remove(store: *mut Store<'_>, run: isize) {
    unsafe { &mut *store }.remove(run);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_remove_empty(store: *mut Store<'_>, run: isize) {
    unsafe { &mut *store }.remove_empty(run);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_merge(store: *mut Store<'_>, run: isize) {
    unsafe { &mut *store }.merge_previous(run);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_fill(
    store: *mut Store<'_>,
    pos: isize,
    value: c_int,
    length: isize,
) -> Fill {
    let result = unsafe { &mut *store }.fill(pos, value, length);
    match result {
        Some((pos, length)) => Fill {
            pos,
            length,
            changed: true,
        },
        None => Fill {
            pos,
            length,
            changed: false,
        },
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_insert(
    store: *mut Store<'_>,
    pos: isize,
    length: isize,
) {
    unsafe { &mut *store }.insert_space(pos, length);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_delete(
    store: *mut Store<'_>,
    pos: isize,
    length: isize,
) {
    unsafe { &mut *store }.delete(pos, length);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_next(
    store: *const Store<'_>,
    pos: isize,
    end: isize,
) -> isize {
    let store = unsafe { &*store };
    let run = store.partition_from(pos);
    if run < store.runs() {
        let change = store.position(run);
        if change > pos {
            return change;
        }
        let next = store.position(run + 1);
        if next > pos {
            return next;
        }
        if pos < end {
            return end;
        }
    }
    end.wrapping_add(1)
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_all_same(store: *const Store<'_>) -> bool {
    let store = unsafe { &*store };
    (1..store.runs()).all(|run| store.style(run) == store.style(run - 1))
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_find(
    store: *const Store<'_>,
    value: c_int,
    start: isize,
) -> isize {
    let store = unsafe { &*store };
    if start < store.length() {
        let run = if start == 0 {
            0
        } else {
            store.first_run(start)
        };
        if store.style(run) == value {
            return start;
        }
        if let Some(found) = (run + 1..store.runs()).find(|&run| store.style(run) == value) {
            return store.position(found);
        }
    }
    -1
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_scintilla_run_check(store: *const Store<'_>) -> c_int {
    unsafe { &*store }.check()
}
