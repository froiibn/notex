//! Bounded document pages and byte/surrogate-half positions for the matcher.
use super::{Bookmark, Document, policy};
use crate::boost_regex_engine::Input;
use std::{cell::RefCell, ffi::c_void};
const PAGE: usize = 4096;
struct Page {
    start: usize,
    length: usize,
    bytes: [u8; PAGE + 8],
}
pub(super) struct DocumentInput<'a> {
    document: &'a Document,
    wide: bool,
    end: isize,
    cache: RefCell<Page>,
}
impl<'a> DocumentInput<'a> {
    pub fn new(document: &'a Document, end: isize, wide: bool) -> Self {
        Self {
            document,
            wide,
            end,
            cache: RefCell::new(Page {
                start: usize::MAX,
                length: 0,
                bytes: [0; PAGE + 8],
            }),
        }
    }
    fn byte(&self, position: isize) -> u8 {
        if position < 0 || position >= self.document.length() {
            return 0;
        }
        let position = position as usize;
        {
            let cache = self.cache.borrow();
            if position >= cache.start && position - cache.start < cache.length {
                return cache.bytes[position - cache.start];
            }
        }
        let start = position / PAGE * PAGE;
        let count = (self.document.length() as usize - start).min(PAGE + 8);
        let mut cache = self.cache.borrow_mut();
        unsafe {
            (self.document.copy)(
                self.document.context,
                start as isize,
                cache.bytes.as_mut_ptr(),
                count,
            )
        };
        cache.start = start;
        cache.length = count;
        cache.bytes[position - start]
    }
    fn cursor(&self, position: usize) -> policy::Utf16Cursor {
        let mut cursor = policy::Utf16Cursor {
            position: (position >> 1) as isize,
            end: self.end,
            ..Default::default()
        };
        unsafe {
            policy::notex_regex_utf16_cursor(
                &mut cursor,
                0,
                (self as *const Self).cast_mut().cast(),
                read,
            )
        };
        cursor.index = (position & 1) as i32;
        cursor
    }
    pub fn bookmark(&self, position: usize) -> Bookmark {
        if !self.wide {
            return Bookmark {
                byte: (position >> 1) as isize,
                search_end: self.end,
                ..Default::default()
            };
        }
        let cursor = self.cursor(position);
        Bookmark {
            byte: cursor.position,
            index: cursor.index,
            characters: cursor.characters,
            utf8_length: cursor.utf8_length,
            utf16_length: cursor.utf16_length,
            search_end: self.end,
        }
    }
    /// The character before the one that starts at `byte`.
    fn before(&self, byte: usize) -> policy::Utf16Cursor {
        let mut cursor = policy::Utf16Cursor {
            position: byte as isize,
            end: self.end,
            ..Default::default()
        };
        unsafe {
            policy::notex_regex_utf16_cursor(
                &mut cursor,
                2,
                (self as *const Self).cast_mut().cast(),
                read,
            )
        };
        cursor
    }
    pub fn end(&self) -> usize {
        (self.end as usize) << 1
    }
}
unsafe extern "C" fn read(context: *mut c_void, position: isize) -> u8 {
    unsafe { &*context.cast::<DocumentInput<'_>>() }.byte(position)
}
impl Input for DocumentInput<'_> {
    fn unit(&self, position: usize) -> Option<u16> {
        if position >= self.end() {
            return None;
        }
        if !self.wide {
            return Some(u16::from(self.byte((position >> 1) as isize)));
        }
        let cursor = self.cursor(position);
        Some(cursor.characters[cursor.index as usize])
    }
    fn next(&self, position: usize) -> usize {
        if !self.wide || position >= self.end() {
            return position.saturating_add(2);
        }
        let mut cursor = self.cursor(position);
        unsafe {
            policy::notex_regex_utf16_cursor(
                &mut cursor,
                1,
                (self as *const Self).cast_mut().cast(),
                read,
            )
        };
        ((cursor.position as usize) << 1) | (cursor.index as usize)
    }
    fn previous(&self, position: usize) -> Option<usize> {
        if position == 0 {
            return None;
        }
        if !self.wide {
            return position.checked_sub(2);
        }
        if position & 1 != 0 {
            return Some(position - 1);
        }
        let cursor = self.before(position >> 1);
        Some(((cursor.position as usize) << 1) | cursor.index as usize)
    }
    fn adjacent(&self, position: usize) -> Option<usize> {
        if !self.wide || position == 0 || position & 1 != 0 {
            return self.previous(position);
        }
        let cursor = self.before(position >> 1);
        let after = (cursor.position + cursor.utf8_length as isize).min(self.end);
        (after as usize == position >> 1)
            .then_some(((cursor.position as usize) << 1) | cursor.index as usize)
    }
    fn same(&self, first: usize, second: usize) -> bool {
        first >> 1 == second >> 1
    }
}
