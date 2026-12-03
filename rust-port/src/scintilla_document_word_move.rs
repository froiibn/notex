// Cursor word boundaries and selection expansion for Scintilla.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const SPACE: c_int = 0;
const WORD: c_int = 2;

#[repr(C)]
struct Character {
    class: c_int,
    width: u32,
}

type Read = unsafe extern "C" fn(*mut c_void, isize, bool) -> Character;

struct Cursor {
    context: *mut c_void,
    read: Read,
    position: isize,
    length: isize,
    forward: bool,
}

impl Cursor {
    fn in_range(&self) -> bool {
        if self.forward {
            self.position < self.length
        } else {
            self.position > 0
        }
    }

    fn character(&self) -> Result<Character, ()> {
        let character = unsafe { (self.read)(self.context, self.position, self.forward) };
        if character.class < 0 {
            Err(())
        } else {
            Ok(character)
        }
    }

    fn consume(&mut self, class: c_int) -> Result<(), ()> {
        while self.in_range() {
            let character = self.character()?;
            if character.class != class || character.width == 0 {
                break;
            }
            let width = character.width as isize;
            self.position += if self.forward { width } else { -width };
        }
        Ok(())
    }

    fn spaces_then_run(&mut self) -> Result<(), ()> {
        self.consume(SPACE)?;
        if self.in_range() {
            self.consume(self.character()?.class)?;
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_word_move(
    context: *mut c_void,
    read: Read,
    position: isize,
    length: isize,
    direction: c_int,
    mode: u8,
    only_word: bool,
) -> isize {
    let mut cursor = Cursor {
        context,
        read,
        position,
        length,
        forward: direction >= 0,
    };
    let moved = match mode {
        0 => {
            let initial = if !only_word && (!cursor.forward || cursor.in_range()) {
                let Ok(character) = cursor.character() else {
                    return position;
                };
                character.class
            } else {
                WORD
            };
            cursor.consume(initial)
        }
        1 if cursor.forward => cursor
            .character()
            .and_then(|character| cursor.consume(character.class))
            .and_then(|()| cursor.consume(SPACE)),
        1 => cursor.spaces_then_run(),
        2 if cursor.forward => cursor.spaces_then_run(),
        2 if cursor.in_range() => {
            let Ok(character) = cursor.character() else {
                return position;
            };
            let skip_run = if character.class != SPACE {
                cursor.consume(character.class)
            } else {
                Ok(())
            };
            skip_run.and_then(|()| cursor.consume(SPACE))
        }
        _ => Ok(()),
    };
    moved.map_or(position, |()| cursor.position)
}
