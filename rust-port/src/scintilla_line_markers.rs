// Marker handle and line edit policy over Scintilla's native sparse storage.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

type EditSlot = unsafe extern "C" fn(*mut c_void, isize) -> bool;

#[repr(C)]
struct Operations {
    length: unsafe extern "C" fn(*mut c_void) -> isize,
    insert_slots: unsafe extern "C" fn(*mut c_void, isize, isize) -> bool,
    remove_slot: EditSlot,
    present: EditSlot,
    merge_slots: EditSlot,
    insert_marker: unsafe extern "C" fn(*mut c_void, isize, c_int, c_int) -> bool,
    reset_slot: unsafe extern "C" fn(*mut c_void, isize),
    remove_number: unsafe extern "C" fn(*mut c_void, isize, c_int, bool, *mut bool) -> bool,
    find_handle: unsafe extern "C" fn(*mut c_void, c_int) -> isize,
    remove_handle: unsafe extern "C" fn(*mut c_void, isize, c_int) -> bool,
}

#[repr(C)]
struct Markers<'a> {
    context: *mut c_void,
    ops: &'a Operations,
}

impl Markers<'_> {
    fn length(&self) -> isize {
        unsafe { (self.ops.length)(self.context) }
    }

    fn has_slot(&self, line: isize) -> bool {
        unsafe { (self.ops.present)(self.context, line) }
    }

    fn insert_slots(&self, line: isize, count: isize) -> bool {
        unsafe { (self.ops.insert_slots)(self.context, line, count) }
    }

    fn merge(&self, line: isize) -> bool {
        line < 0
            || line >= self.length() - 1
            || !self.has_slot(line + 1)
            || unsafe { (self.ops.merge_slots)(self.context, line) }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_insert(markers: &Markers<'_>, line: isize, count: isize) -> bool {
    markers.length() == 0 || markers.insert_slots(line, count)
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_merge(markers: &Markers<'_>, line: isize) -> bool {
    markers.merge(line)
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_remove_line(markers: &Markers<'_>, line: isize) -> bool {
    if line < 0 || line >= markers.length() {
        return true;
    }
    // A deleted line's marks stay attached to the preceding document line.
    (line == 0 || markers.merge(line - 1))
        && unsafe { (markers.ops.remove_slot)(markers.context, line) }
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_add(
    markers: &Markers<'_>,
    current: &mut c_int,
    line: isize,
    number: c_int,
    document_lines: isize,
) -> c_int {
    *current = current.wrapping_add(1);
    if markers.length() == 0 && !markers.insert_slots(0, document_lines) {
        return -1;
    }
    if line < 0 || line >= markers.length() {
        return -1;
    }
    if unsafe { (markers.ops.insert_marker)(markers.context, line, *current, number) } {
        *current
    } else {
        -1
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_delete(
    markers: &Markers<'_>,
    line: isize,
    number: c_int,
    all: bool,
    changed: &mut bool,
) -> bool {
    if line < 0 || line >= markers.length() || !markers.has_slot(line) {
        *changed = false;
        true
    } else if number == -1 {
        unsafe { (markers.ops.reset_slot)(markers.context, line) };
        *changed = true;
        true
    } else {
        unsafe { (markers.ops.remove_number)(markers.context, line, number, all, changed) }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_line_markers_delete_handle(markers: &Markers<'_>, handle: c_int) -> bool {
    let line = unsafe { (markers.ops.find_handle)(markers.context, handle) };
    line < 0 || unsafe { (markers.ops.remove_handle)(markers.context, line, handle) }
}
