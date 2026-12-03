// Action coalescing and undo/redo traversal for Scintilla.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const INSERT: u8 = 0;
const REMOVE: u8 = 1;
const CONTAINER: u8 = 2;

#[repr(C)]
struct UndoState {
    current: c_int,
    save_point: c_int,
    tentative: c_int,
    depth: c_int,
    detach: c_int,
    detached: bool,
}

#[repr(C)]
struct Incoming {
    position: isize,
    length: isize,
    kind: u8,
    coalesces: bool,
}

#[repr(C)]
struct AppendPlan {
    save_point: c_int,
    detach: c_int,
    detached: bool,
    start_sequence: bool,
    may_coalesce: bool,
}

#[repr(C)]
struct Flags {
    kind: u8,
    coalesces: bool,
}

type ReadFlags = unsafe extern "C" fn(*const c_void, c_int) -> Flags;

#[repr(C)]
struct Actions {
    context: *const c_void,
    flags: ReadFlags,
    position: unsafe extern "C" fn(*const c_void, c_int) -> isize,
    length: unsafe extern "C" fn(*const c_void, c_int) -> isize,
}

impl Actions {
    fn flags(&self, index: c_int) -> Flags {
        unsafe { (self.flags)(self.context, index) }
    }

    fn coalesces(&self, state: &UndoState, plan: &AppendPlan, incoming: &Incoming) -> bool {
        if state.current <= 0 {
            return false;
        }
        let mut target = state.current - 1;
        let mut prior = self.flags(target);
        if state.depth != 0 {
            return prior.coalesces;
        }
        while target > 0 && prior.kind == CONTAINER && prior.coalesces {
            target -= 1;
            prior = self.flags(target);
        }
        if state.current == plan.save_point
            || state.current == state.tentative
            || !plan.may_coalesce
            || !prior.coalesces
        {
            return false;
        }
        if incoming.kind == CONTAINER || prior.kind == CONTAINER {
            return true;
        }
        if incoming.kind != prior.kind {
            return false;
        }
        match incoming.kind {
            INSERT => {
                let position = unsafe { (self.position)(self.context, target) };
                let length = unsafe { (self.length)(self.context, target) };
                incoming.position == position.wrapping_add(length)
            }
            REMOVE if matches!(incoming.length, 1 | 2) => {
                let position = unsafe { (self.position)(self.context, target) };
                incoming.position == position
                    || incoming.position.wrapping_add(incoming.length) == position
            }
            REMOVE => false,
            _ => true,
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_undo_plan_append(
    state: &UndoState,
    incoming: &Incoming,
    actions: &Actions,
) -> AppendPlan {
    let mut plan = AppendPlan {
        save_point: state.save_point,
        detach: state.detach,
        detached: state.detached,
        start_sequence: false,
        may_coalesce: state.depth > 0 || incoming.coalesces,
    };
    if state.current < state.save_point {
        plan.save_point = -1;
        if !state.detached {
            plan.detach = state.current;
            plan.detached = true;
        }
    } else if state.detached && state.detach > state.current {
        plan.detach = state.current;
    }
    plan.start_sequence = !actions.coalesces(state, &plan, incoming);
    plan
}

#[unsafe(no_mangle)]
extern "C" fn notex_undo_group_start(current: c_int, actions: &Actions) -> c_int {
    if current <= 0 {
        return 0;
    }
    let mut index = current - 1;
    while index > 0 && actions.flags(index - 1).coalesces {
        index -= 1;
    }
    current - index
}

#[unsafe(no_mangle)]
extern "C" fn notex_redo_group_start(current: c_int, count: c_int, actions: &Actions) -> c_int {
    if current >= count {
        return 0;
    }
    let last = count - 1;
    let mut index = current;
    while index < last && actions.flags(index).coalesces {
        index += 1;
    }
    index - current + 1
}
