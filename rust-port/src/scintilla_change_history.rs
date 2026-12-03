// Document edition history over Scintilla's native sparse storage.
// Copyright 2022 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_uint, c_void};

const ORIGINAL: c_int = 0;
const REVERTED_ORIGINAL: c_int = 1;
const SAVED: c_int = 2;
const MODIFIED: c_int = 3;
const REVERTED_CHANGE: c_int = 4;

#[derive(Clone, Copy)]
#[repr(C)]
struct Edition {
    value: c_int,
    count: c_int,
}

#[repr(C)]
struct Editions {
    data: *mut Edition,
    len: usize,
    present: bool,
}

impl Editions {
    fn iter(&self) -> impl Iterator<Item = Edition> + '_ {
        (0..self.len).map(|index| unsafe { self.data.add(index).read() })
    }

    fn mark_saved(&self) {
        for index in 0..self.len {
            let entry = unsafe { &mut *self.data.add(index) };
            if entry.value == MODIFIED {
                entry.value = SAVED;
            }
        }
    }
}

#[repr(C)]
struct Span {
    start: isize,
    length: isize,
    edition: c_int,
    count: c_int,
    insertion: bool,
}

type ReadPosition = unsafe extern "C" fn(*mut c_void, isize) -> isize;
type EditRange = unsafe extern "C" fn(*mut c_void, isize, isize) -> bool;
type MarkDeletion = unsafe extern "C" fn(*mut c_void, isize, Edition) -> bool;

#[repr(C)]
struct Operations {
    length: unsafe extern "C" fn(*mut c_void) -> isize,
    edition_at: unsafe extern "C" fn(*mut c_void, isize) -> c_int,
    run_end: ReadPosition,
    next_deletion: ReadPosition,
    editions_at: unsafe extern "C" fn(*mut c_void, isize) -> Editions,
    insert_space: EditRange,
    delete_range: EditRange,
    fill_run: unsafe extern "C" fn(*mut c_void, isize, isize, c_int) -> bool,
    push_deletion: MarkDeletion,
    prepend_deletion: MarkDeletion,
    clear_deletion: unsafe extern "C" fn(*mut c_void, isize) -> bool,
    move_deletion: EditRange,
    pop_deletions: unsafe extern "C" fn(*mut c_void, isize, c_int, c_int),
    stack_add_step: unsafe extern "C" fn(*mut c_void) -> bool,
    stack_push_insertion: unsafe extern "C" fn(*mut c_void, isize, isize, c_int) -> bool,
    stack_push_deletion: MarkDeletion,
    stack_pop_step: unsafe extern "C" fn(*mut c_void) -> c_int,
    stack_pop_span: unsafe extern "C" fn(*mut c_void, c_int) -> Span,
    stack_save_point: unsafe extern "C" fn(*mut c_void),
}

#[repr(C)]
struct Log<'a> {
    context: *mut c_void,
    ops: &'a Operations,
}

impl Log<'_> {
    fn length(&self) -> isize {
        unsafe { (self.ops.length)(self.context) }
    }

    fn edition_at(&self, pos: isize) -> c_int {
        unsafe { (self.ops.edition_at)(self.context, pos) }
    }

    fn run_end(&self, pos: isize) -> isize {
        unsafe { (self.ops.run_end)(self.context, pos) }
    }

    fn next_deletion(&self, pos: isize) -> isize {
        unsafe { (self.ops.next_deletion)(self.context, pos) }
    }

    fn editions(&self, pos: isize) -> Editions {
        unsafe { (self.ops.editions_at)(self.context, pos) }
    }

    fn fill_run(&self, pos: isize, length: isize, value: c_int) -> bool {
        unsafe { (self.ops.fill_run)(self.context, pos, length, value) }
    }

    fn insert_space(&self, pos: isize, len: isize) -> bool {
        unsafe { (self.ops.insert_space)(self.context, pos, len) }
    }

    fn delete_range(&self, pos: isize, len: isize) -> bool {
        unsafe { (self.ops.delete_range)(self.context, pos, len) }
    }

    fn push_deletion(&self, pos: isize, value: c_int) -> bool {
        unsafe { (self.ops.push_deletion)(self.context, pos, Edition { value, count: 1 }) }
    }

    fn save_range(&self, pos: isize, len: isize) -> bool {
        if !unsafe { (self.ops.stack_add_step)(self.context) } {
            return false;
        }
        let end = pos + len;
        let mut run = if self.edition_at(pos) == ORIGINAL {
            self.run_end(pos)
        } else {
            pos
        };
        while run < end {
            let run_end = self.run_end(run);
            if !unsafe {
                (self.ops.stack_push_insertion)(
                    self.context,
                    run,
                    run_end.min(end) - run,
                    self.edition_at(run),
                )
            } {
                return false;
            }
            run = self.run_end(run_end);
        }
        let mut at = pos + 1;
        while at <= end {
            for edition in self.editions(at).iter() {
                if !unsafe { (self.ops.stack_push_deletion)(self.context, at, edition) } {
                    return false;
                }
            }
            at = self.next_deletion(at);
        }
        true
    }

    fn collapse_range(&self, pos: isize, len: isize) -> bool {
        let end = pos + len;
        let mut at = pos + 1;
        while at <= end {
            let editions = self.editions(at);
            if editions.present {
                for edition in editions.iter() {
                    if !unsafe { (self.ops.push_deletion)(self.context, pos, edition) } {
                        return false;
                    }
                }
                if !unsafe { (self.ops.clear_deletion)(self.context, at) } {
                    return false;
                }
            }
            at = self.next_deletion(at);
        }
        true
    }

    fn save_for_delete(&self, pos: isize, len: isize) -> bool {
        self.save_range(pos, len) && self.collapse_range(pos, len)
    }

    fn delete_saving_history(&self, pos: isize, len: isize) -> bool {
        self.save_for_delete(pos, len) && self.delete_range(pos, len)
    }

    fn pop_deletion(&self, pos: isize, len: isize) -> bool {
        if !unsafe { (self.ops.move_deletion)(self.context, pos + len, pos) } {
            return false;
        }
        unsafe { (self.ops.pop_deletions)(self.context, pos, 1, ORIGINAL) };
        let mut remaining = unsafe { (self.ops.stack_pop_step)(self.context) };
        while remaining > 0 {
            let span = unsafe { (self.ops.stack_pop_span)(self.context, remaining) };
            if span.insertion {
                if !self.fill_run(span.start, span.length, span.edition) {
                    return false;
                }
            } else {
                unsafe { (self.ops.pop_deletions)(self.context, pos, span.count, span.edition) };
                let edition = Edition {
                    value: span.edition,
                    count: span.count,
                };
                if !unsafe { (self.ops.prepend_deletion)(self.context, span.start, edition) } {
                    return false;
                }
            }
            remaining -= span.count;
        }
        self.editions(pos).len != 0 || unsafe { (self.ops.clear_deletion)(self.context, pos) }
    }

    fn save_point(&self) -> bool {
        unsafe { (self.ops.stack_save_point)(self.context) };
        let length = self.length();
        let mut run = 0;
        while run < length {
            let end = self.run_end(run);
            if self.edition_at(run) == MODIFIED && !self.fill_run(run, end - run, SAVED) {
                return false;
            }
            run = end;
        }
        let mut at = 0;
        while at <= length {
            self.editions(at).mark_saved();
            at = self.next_deletion(at);
        }
        true
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_log_save_range(log: &Log<'_>, pos: isize, len: isize) -> bool {
    log.save_range(pos, len)
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_log_collapse_range(log: &Log<'_>, pos: isize, len: isize) -> bool {
    log.collapse_range(pos, len)
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_log_pop_deletion(log: &Log<'_>, pos: isize, len: isize) -> bool {
    log.pop_deletion(pos, len)
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_log_save_point(log: &Log<'_>) -> bool {
    log.save_point()
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_log_deletion_count(log: &Log<'_>, pos: isize, len: isize) -> usize {
    let end = pos + len;
    let mut count = 0;
    let mut at = pos;
    while at <= end {
        count += log
            .editions(at)
            .iter()
            .map(|edition| edition.count as usize)
            .sum::<usize>();
        at = log.next_deletion(at);
    }
    count
}

fn edited(before_save: bool) -> c_int {
    if before_save { SAVED } else { MODIFIED }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_insert(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
    len: isize,
    collect: bool,
    before_save: bool,
) -> bool {
    let value = if collect {
        edited(before_save)
    } else {
        ORIGINAL
    };
    log.insert_space(pos, len)
        && log.fill_run(pos, len, value)
        && unsafe { reversion.as_ref() }.is_none_or(|reversion| {
            reversion.insert_space(pos, len) && (!before_save || reversion.pop_deletion(pos, len))
        })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_delete(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
    len: isize,
    reverting: bool,
) -> bool {
    log.delete_range(pos, len)
        && unsafe { reversion.as_ref() }.is_none_or(|reversion| {
            reversion.delete_saving_history(pos, len)
                && (!reverting || reversion.push_deletion(pos, REVERTED_ORIGINAL))
        })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_delete_saving_history(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
    len: isize,
    before_save: bool,
    detached: bool,
) -> bool {
    log.delete_saving_history(pos, len)
        && log.push_deletion(pos, edited(before_save))
        && unsafe { reversion.as_ref() }.is_none_or(|reversion| {
            (!detached || reversion.save_for_delete(pos, len)) && reversion.delete_range(pos, len)
        })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_undo_delete(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
    len: isize,
    detached: bool,
) -> bool {
    log.insert_space(pos, len)
        && log.pop_deletion(pos, len)
        && unsafe { reversion.as_ref() }.is_none_or(|reversion| {
            reversion.insert_space(pos, len)
                && (detached || reversion.fill_run(pos, len, REVERTED_ORIGINAL))
        })
}

#[unsafe(no_mangle)]
extern "C" fn notex_change_history_create_edition(
    log: &Log<'_>,
    pos: isize,
    len: isize,
    epoch: c_int,
) -> bool {
    if pos > log.length() {
        true
    } else if len != 0 {
        log.fill_run(pos, len, epoch)
    } else {
        log.push_deletion(pos, epoch)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_edition_at(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
) -> c_int {
    let edition = log.edition_at(pos);
    if unsafe { reversion.as_ref() }.is_some_and(|reversion| reversion.edition_at(pos) != 0) {
        if edition > ORIGINAL {
            REVERTED_CHANGE
        } else {
            REVERTED_ORIGINAL
        }
    } else {
        edition
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_run_end(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
) -> isize {
    let end = log.run_end(pos);
    unsafe { reversion.as_ref() }.map_or(end, |reversion| end.min(reversion.run_end(pos)))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_deletion_mask(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
) -> c_uint {
    let bit = |edition: c_int| 1u32.wrapping_shl(edition.wrapping_sub(1) as u32);
    let mut mask = log
        .editions(pos)
        .iter()
        .fold(0, |mask, edition| mask | bit(edition.value));
    if unsafe { reversion.as_ref() }.is_some_and(|reversion| reversion.editions(pos).present) {
        mask |= if mask & (bit(SAVED) | bit(MODIFIED)) == 0 {
            bit(REVERTED_ORIGINAL)
        } else {
            bit(REVERTED_CHANGE)
        };
    }
    mask
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_history_next_deletion(
    log: &Log<'_>,
    reversion: *const Log<'_>,
    pos: isize,
) -> isize {
    let next = log.next_deletion(pos);
    unsafe { reversion.as_ref() }.map_or(next, |reversion| next.min(reversion.next_deletion(pos)))
}
