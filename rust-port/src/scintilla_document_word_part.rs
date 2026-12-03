// Scintilla word-part movement with native character and word classifications.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

#[derive(Clone, Copy)]
#[repr(C)]
struct Character {
    code: u32,
    width: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Lower,
    Upper,
    Digit,
    Punctuation,
    Space,
    NonAscii,
    Other,
}

impl Character {
    fn kind(self) -> Kind {
        match self.code {
            0..=0x7f => {
                let byte = self.code as u8;
                if byte.is_ascii_lowercase() {
                    Kind::Lower
                } else if byte.is_ascii_uppercase() {
                    Kind::Upper
                } else if byte.is_ascii_digit() {
                    Kind::Digit
                } else if byte.is_ascii_punctuation() {
                    Kind::Punctuation
                } else if matches!(byte, b' ' | b'\t'..=b'\r') {
                    Kind::Space
                } else {
                    Kind::Other
                }
            }
            _ => Kind::NonAscii,
        }
    }

    fn width(self) -> isize {
        self.width as isize
    }
}

type Read = unsafe extern "C" fn(*mut c_void, isize, bool) -> Character;
type Separator = unsafe extern "C" fn(*mut c_void, u32) -> c_int;

struct Document {
    context: *mut c_void,
    read: Read,
    separator: Separator,
}

impl Document {
    fn after(&self, position: isize) -> Character {
        unsafe { (self.read)(self.context, position, false) }
    }

    fn before(&self, position: isize) -> Character {
        unsafe { (self.read)(self.context, position, true) }
    }

    fn separator(&self, character: Character) -> Result<bool, ()> {
        if character.kind() != Kind::Punctuation {
            return Ok(false);
        }
        match unsafe { (self.separator)(self.context, character.code) } {
            -1 => Err(()),
            1 => Ok(true),
            _ => Ok(false),
        }
    }

    fn left(&self, mut position: isize) -> Result<isize, ()> {
        if position <= 0 {
            return Ok(position);
        }
        position -= self.before(position).width();
        let mut current = self.after(position);
        while position > 0 && self.separator(current)? {
            position -= self.before(position).width();
            current = self.after(position);
        }
        if position <= 0 {
            return Ok(position);
        }

        let initial = current.kind();
        position -= self.before(position).width();
        current = self.after(position);
        if initial == Kind::Other {
            return Ok(position + current.width());
        }
        while position > 0 && current.kind() == initial {
            position -= self.before(position).width();
            current = self.after(position);
        }
        let stopped = current.kind();
        if stopped != initial && !(initial == Kind::Lower && stopped == Kind::Upper) {
            position += current.width();
        }
        Ok(position)
    }

    fn right(&self, mut position: isize, length: isize) -> Result<isize, ()> {
        let mut current = self.after(position);
        while position < length && self.separator(current)? {
            position += current.width();
            current = self.after(position);
        }
        let initial = current.kind();
        if initial == Kind::Other {
            return Ok(position + current.width());
        }
        let mut run = initial;
        if initial == Kind::Upper {
            let next = self.after(position + current.width());
            if next.kind() == Kind::Lower {
                position += current.width();
                current = next;
                run = Kind::Lower;
            }
        }
        while position < length && current.kind() == run {
            position += current.width();
            current = self.after(position);
        }
        if initial == Kind::Upper && current.kind() == Kind::Lower {
            let preceding = self.before(position);
            if preceding.kind() == Kind::Upper {
                position -= preceding.width();
            }
        }
        Ok(position)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_word_part(
    context: *mut c_void,
    read: Read,
    separator: Separator,
    position: isize,
    length: isize,
    right: bool,
) -> isize {
    let doc = Document {
        context,
        read,
        separator,
    };
    if right {
        doc.right(position, length)
    } else {
        doc.left(position)
    }
    .unwrap_or(position)
}
