#![allow(
    clippy::missing_const_for_thread_local,
    reason = "GNU Clippy also reports the explicit const initializer on Windows"
)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CheckMenuItem, EnableMenuItem, HMENU, MF_BYCOMMAND, MF_CHECKED, MF_ENABLED, MF_GRAYED,
    MF_UNCHECKED, SendMessageW,
};

pub const STREAM: u16 = 42020;
pub const COLUMN: u16 = 42089;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_SETANCHOR: u32 = 2026;
const SCI_SETSEL: u32 = 2160;
const SCI_CHANGESELECTIONMODE: u32 = 2659;

#[derive(Clone, Copy)]
struct Mark {
    position: usize,
    command: u16,
}

thread_local! {
    static MARKS: RefCell<BTreeMap<usize, Mark>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn toggle(editor: HWND, command: u16) {
    let current = unsafe { SendMessageW(editor, SCI_GETCURRENTPOS, 0, 0) }.max(0) as usize;
    let key = editor as usize;
    let finish = MARKS.with_borrow_mut(|marks| match marks.get(&key) {
        Some(mark) if mark.command == command => marks.remove(&key),
        Some(_) => None,
        None => {
            marks.insert(
                key,
                Mark {
                    position: current,
                    command,
                },
            );
            None
        }
    });
    if let Some(mark) = finish {
        let column = mark.command == COLUMN;
        unsafe {
            SendMessageW(editor, SCI_CHANGESELECTIONMODE, usize::from(column), 0);
            SendMessageW(
                editor,
                if column { SCI_SETANCHOR } else { SCI_SETSEL },
                mark.position,
                current as isize,
            );
        }
    }
}

pub fn marked(editor: HWND) -> bool {
    MARKS.with_borrow(|marks| marks.contains_key(&(editor as usize)))
}

pub fn modified(editor: HWND, kind: i32, position: isize, length: isize) {
    let (Ok(position), Ok(length)) = (usize::try_from(position), usize::try_from(length)) else {
        return;
    };
    MARKS.with_borrow_mut(|marks| {
        if let Some(mark) = marks.get_mut(&(editor as usize)) {
            mark.adjust(kind, position, length);
        }
    });
}

impl Mark {
    fn adjust(&mut self, kind: i32, position: usize, length: usize) {
        if position < self.position.saturating_sub(1) {
            if kind & 1 != 0 {
                self.position = self.position.saturating_add(length);
            } else if kind & 2 != 0 {
                self.position = self.position.saturating_sub(length).max(position);
            }
        }
    }
}

pub fn sync_menu(menu: HMENU, editor: HWND) {
    let active = MARKS.with_borrow(|marks| marks.get(&(editor as usize)).map(|mark| mark.command));
    for command in [STREAM, COLUMN] {
        let checked = active == Some(command);
        let enabled = active.is_none_or(|id| id == command);
        unsafe {
            CheckMenuItem(
                menu,
                command.into(),
                MF_BYCOMMAND | if checked { MF_CHECKED } else { MF_UNCHECKED },
            );
            EnableMenuItem(
                menu,
                command.into(),
                MF_BYCOMMAND | if enabled { MF_ENABLED } else { MF_GRAYED },
            );
        }
    }
}

pub fn clear() {
    MARKS.with_borrow_mut(BTreeMap::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_anchor_through_insert_and_deletion() {
        let mut mark = Mark {
            position: 9,
            command: STREAM,
        };
        mark.adjust(1, 4, 3);
        assert_eq!(mark.position, 12);
        mark.adjust(1, 11, 5);
        assert_eq!(mark.position, 12);
        mark.adjust(2, 3, 2);
        assert_eq!(mark.position, 10);
        mark.adjust(2, 4, 11);
        assert_eq!(mark.position, 4);
    }
}
