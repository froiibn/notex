// Rust port of Scintilla's KeyMap.h and KeyMap.cxx: a mapping between keystrokes and
// commands.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Keys, modifiers and messages are the integers of `Scintilla::Keys`, `KeyMod` and
// `Message`, so any value the original enum classes can hold can be assigned. The
// default table is the Windows one (not `OS_X_KEYS`), in the original order.

use std::collections::BTreeMap;

/// `Scintilla::Keys`: the non-character keys. Character keys are their ASCII code.
pub mod keys {
    pub const DOWN: i32 = 300;
    pub const UP: i32 = 301;
    pub const LEFT: i32 = 302;
    pub const RIGHT: i32 = 303;
    pub const HOME: i32 = 304;
    pub const END: i32 = 305;
    pub const PRIOR: i32 = 306;
    pub const NEXT: i32 = 307;
    pub const DELETE: i32 = 308;
    pub const INSERT: i32 = 309;
    pub const ESCAPE: i32 = 7;
    pub const BACK: i32 = 8;
    pub const TAB: i32 = 9;
    pub const RETURN: i32 = 13;
    pub const ADD: i32 = 310;
    pub const SUBTRACT: i32 = 311;
    pub const DIVIDE: i32 = 312;
    pub const WIN: i32 = 313;
    pub const R_WIN: i32 = 314;
    pub const MENU: i32 = 315;
}

/// `Scintilla::KeyMod` and the `SCI_*` modifier shorthands of KeyMap.h.
pub mod key_mod {
    pub const NORM: i32 = 0;
    pub const SHIFT: i32 = 1;
    pub const CTRL: i32 = 2;
    pub const ALT: i32 = 4;
    pub const SUPER: i32 = 8;
    pub const META: i32 = 16;
    /// `SCI_CSHIFT`.
    pub const CSHIFT: i32 = CTRL | SHIFT;
    /// `SCI_ASHIFT`.
    pub const ASHIFT: i32 = ALT | SHIFT;
    /// `SCI_CTRL_META`: exactly the Ctrl key (Windows).
    pub const CTRL_META: i32 = CTRL;
    /// `SCI_SCTRL_META`.
    pub const SCTRL_META: i32 = CTRL | SHIFT;
}

/// The `Scintilla::Message` values the default key table uses.
pub mod message {
    pub const REDO: i32 = 2011;
    pub const SELECT_ALL: i32 = 2013;
    pub const UNDO: i32 = 2176;
    pub const CUT: i32 = 2177;
    pub const COPY: i32 = 2178;
    pub const PASTE: i32 = 2179;
    pub const CLEAR: i32 = 2180;
    pub const LINE_DOWN: i32 = 2300;
    pub const LINE_DOWN_EXTEND: i32 = 2301;
    pub const LINE_UP: i32 = 2302;
    pub const LINE_UP_EXTEND: i32 = 2303;
    pub const CHAR_LEFT: i32 = 2304;
    pub const CHAR_LEFT_EXTEND: i32 = 2305;
    pub const CHAR_RIGHT: i32 = 2306;
    pub const CHAR_RIGHT_EXTEND: i32 = 2307;
    pub const WORD_LEFT: i32 = 2308;
    pub const WORD_LEFT_EXTEND: i32 = 2309;
    pub const WORD_RIGHT: i32 = 2310;
    pub const WORD_RIGHT_EXTEND: i32 = 2311;
    pub const LINE_END: i32 = 2314;
    pub const LINE_END_EXTEND: i32 = 2315;
    pub const DOCUMENT_START: i32 = 2316;
    pub const DOCUMENT_START_EXTEND: i32 = 2317;
    pub const DOCUMENT_END: i32 = 2318;
    pub const DOCUMENT_END_EXTEND: i32 = 2319;
    pub const PAGE_UP: i32 = 2320;
    pub const PAGE_UP_EXTEND: i32 = 2321;
    pub const PAGE_DOWN: i32 = 2322;
    pub const PAGE_DOWN_EXTEND: i32 = 2323;
    pub const EDIT_TOGGLE_OVERTYPE: i32 = 2324;
    pub const CANCEL: i32 = 2325;
    pub const DELETE_BACK: i32 = 2326;
    pub const TAB: i32 = 2327;
    pub const BACK_TAB: i32 = 2328;
    pub const NEW_LINE: i32 = 2329;
    pub const VC_HOME: i32 = 2331;
    pub const VC_HOME_EXTEND: i32 = 2332;
    pub const ZOOM_IN: i32 = 2333;
    pub const ZOOM_OUT: i32 = 2334;
    pub const DEL_WORD_LEFT: i32 = 2335;
    pub const DEL_WORD_RIGHT: i32 = 2336;
    pub const LINE_CUT: i32 = 2337;
    pub const LINE_DELETE: i32 = 2338;
    pub const LINE_TRANSPOSE: i32 = 2339;
    pub const LOWER_CASE: i32 = 2340;
    pub const UPPER_CASE: i32 = 2341;
    pub const LINE_SCROLL_DOWN: i32 = 2342;
    pub const LINE_SCROLL_UP: i32 = 2343;
    pub const HOME_DISPLAY: i32 = 2345;
    pub const LINE_END_DISPLAY: i32 = 2347;
    pub const SET_ZOOM: i32 = 2373;
    pub const WORD_PART_LEFT: i32 = 2390;
    pub const WORD_PART_LEFT_EXTEND: i32 = 2391;
    pub const WORD_PART_RIGHT: i32 = 2392;
    pub const WORD_PART_RIGHT_EXTEND: i32 = 2393;
    pub const DEL_LINE_LEFT: i32 = 2395;
    pub const DEL_LINE_RIGHT: i32 = 2396;
    pub const PARA_DOWN: i32 = 2413;
    pub const PARA_DOWN_EXTEND: i32 = 2414;
    pub const PARA_UP: i32 = 2415;
    pub const PARA_UP_EXTEND: i32 = 2416;
    pub const LINE_DOWN_RECT_EXTEND: i32 = 2426;
    pub const LINE_UP_RECT_EXTEND: i32 = 2427;
    pub const CHAR_LEFT_RECT_EXTEND: i32 = 2428;
    pub const CHAR_RIGHT_RECT_EXTEND: i32 = 2429;
    pub const VC_HOME_RECT_EXTEND: i32 = 2431;
    pub const LINE_END_RECT_EXTEND: i32 = 2432;
    pub const PAGE_UP_RECT_EXTEND: i32 = 2433;
    pub const PAGE_DOWN_RECT_EXTEND: i32 = 2434;
    pub const LINE_COPY: i32 = 2455;
    pub const SELECTION_DUPLICATE: i32 = 2469;
}

/// A key with its modifiers, ordered by key then modifiers as in the original map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct KeyModifiers {
    pub key: i32,
    pub modifiers: i32,
}

impl KeyModifiers {
    pub const fn new(key: i32, modifiers: i32) -> Self {
        Self { key, modifiers }
    }
}

/// One entry of the default key table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyToCommand {
    pub key: i32,
    pub modifiers: i32,
    pub msg: i32,
}

const fn kc(key: i32, modifiers: i32, msg: i32) -> KeyToCommand {
    KeyToCommand { key, modifiers, msg }
}

/// `Key(ch)`: a character key.
const fn key(ch: u8) -> i32 {
    ch as i32
}

use key_mod::{ALT, ASHIFT, CSHIFT, CTRL, CTRL_META, NORM, SCTRL_META, SHIFT};
use keys::*;
use message as m;

/// `KeyMap::MapDefault` without its terminating zero entry.
pub const MAP_DEFAULT: &[KeyToCommand] = &[
    kc(DOWN, NORM, m::LINE_DOWN),
    kc(DOWN, SHIFT, m::LINE_DOWN_EXTEND),
    kc(DOWN, CTRL_META, m::LINE_SCROLL_DOWN),
    kc(DOWN, ASHIFT, m::LINE_DOWN_RECT_EXTEND),
    kc(UP, NORM, m::LINE_UP),
    kc(UP, SHIFT, m::LINE_UP_EXTEND),
    kc(UP, CTRL_META, m::LINE_SCROLL_UP),
    kc(UP, ASHIFT, m::LINE_UP_RECT_EXTEND),
    kc(key(b'['), CTRL, m::PARA_UP),
    kc(key(b'['), CSHIFT, m::PARA_UP_EXTEND),
    kc(key(b']'), CTRL, m::PARA_DOWN),
    kc(key(b']'), CSHIFT, m::PARA_DOWN_EXTEND),
    kc(LEFT, NORM, m::CHAR_LEFT),
    kc(LEFT, SHIFT, m::CHAR_LEFT_EXTEND),
    kc(LEFT, CTRL_META, m::WORD_LEFT),
    kc(LEFT, SCTRL_META, m::WORD_LEFT_EXTEND),
    kc(LEFT, ASHIFT, m::CHAR_LEFT_RECT_EXTEND),
    kc(RIGHT, NORM, m::CHAR_RIGHT),
    kc(RIGHT, SHIFT, m::CHAR_RIGHT_EXTEND),
    kc(RIGHT, CTRL_META, m::WORD_RIGHT),
    kc(RIGHT, SCTRL_META, m::WORD_RIGHT_EXTEND),
    kc(RIGHT, ASHIFT, m::CHAR_RIGHT_RECT_EXTEND),
    kc(key(b'/'), CTRL, m::WORD_PART_LEFT),
    kc(key(b'/'), CSHIFT, m::WORD_PART_LEFT_EXTEND),
    kc(key(b'\\'), CTRL, m::WORD_PART_RIGHT),
    kc(key(b'\\'), CSHIFT, m::WORD_PART_RIGHT_EXTEND),
    kc(HOME, NORM, m::VC_HOME),
    kc(HOME, SHIFT, m::VC_HOME_EXTEND),
    kc(HOME, CTRL, m::DOCUMENT_START),
    kc(HOME, CSHIFT, m::DOCUMENT_START_EXTEND),
    kc(HOME, ALT, m::HOME_DISPLAY),
    kc(HOME, ASHIFT, m::VC_HOME_RECT_EXTEND),
    kc(END, NORM, m::LINE_END),
    kc(END, SHIFT, m::LINE_END_EXTEND),
    kc(END, CTRL, m::DOCUMENT_END),
    kc(END, CSHIFT, m::DOCUMENT_END_EXTEND),
    kc(END, ALT, m::LINE_END_DISPLAY),
    kc(END, ASHIFT, m::LINE_END_RECT_EXTEND),
    kc(PRIOR, NORM, m::PAGE_UP),
    kc(PRIOR, SHIFT, m::PAGE_UP_EXTEND),
    kc(PRIOR, ASHIFT, m::PAGE_UP_RECT_EXTEND),
    kc(NEXT, NORM, m::PAGE_DOWN),
    kc(NEXT, SHIFT, m::PAGE_DOWN_EXTEND),
    kc(NEXT, ASHIFT, m::PAGE_DOWN_RECT_EXTEND),
    kc(DELETE, NORM, m::CLEAR),
    kc(DELETE, SHIFT, m::CUT),
    kc(DELETE, CTRL, m::DEL_WORD_RIGHT),
    kc(DELETE, CSHIFT, m::DEL_LINE_RIGHT),
    kc(INSERT, NORM, m::EDIT_TOGGLE_OVERTYPE),
    kc(INSERT, SHIFT, m::PASTE),
    kc(INSERT, CTRL, m::COPY),
    kc(ESCAPE, NORM, m::CANCEL),
    kc(BACK, NORM, m::DELETE_BACK),
    kc(BACK, SHIFT, m::DELETE_BACK),
    kc(BACK, CTRL, m::DEL_WORD_LEFT),
    kc(BACK, ALT, m::UNDO),
    kc(BACK, CSHIFT, m::DEL_LINE_LEFT),
    kc(key(b'Z'), CTRL, m::UNDO),
    kc(key(b'Y'), CTRL, m::REDO),
    kc(key(b'X'), CTRL, m::CUT),
    kc(key(b'C'), CTRL, m::COPY),
    kc(key(b'V'), CTRL, m::PASTE),
    kc(key(b'A'), CTRL, m::SELECT_ALL),
    kc(TAB, NORM, m::TAB),
    kc(TAB, SHIFT, m::BACK_TAB),
    kc(RETURN, NORM, m::NEW_LINE),
    kc(RETURN, SHIFT, m::NEW_LINE),
    kc(ADD, CTRL, m::ZOOM_IN),
    kc(SUBTRACT, CTRL, m::ZOOM_OUT),
    kc(DIVIDE, CTRL, m::SET_ZOOM),
    kc(key(b'L'), CTRL, m::LINE_CUT),
    kc(key(b'L'), CSHIFT, m::LINE_DELETE),
    kc(key(b'T'), CSHIFT, m::LINE_COPY),
    kc(key(b'T'), CTRL, m::LINE_TRANSPOSE),
    kc(key(b'D'), CTRL, m::SELECTION_DUPLICATE),
    kc(key(b'U'), CTRL, m::LOWER_CASE),
    kc(key(b'U'), CSHIFT, m::UPPER_CASE),
];

/// The key bindings of an editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMap {
    kmap: BTreeMap<KeyModifiers, i32>,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyMap {
    /// A key map with the default bindings.
    pub fn new() -> Self {
        let mut map = Self { kmap: BTreeMap::new() };
        // The original stops at the first entry whose key is 0, its terminator.
        for entry in MAP_DEFAULT.iter().take_while(|entry| entry.key != 0) {
            map.assign_cmd_key(entry.key, entry.modifiers, entry.msg);
        }
        map
    }

    pub fn clear(&mut self) {
        self.kmap.clear();
    }

    pub fn assign_cmd_key(&mut self, key: i32, modifiers: i32, msg: i32) {
        self.kmap.insert(KeyModifiers::new(key, modifiers), msg);
    }

    /// The message bound to the key, 0 when there is none.
    pub fn find(&self, key: i32, modifiers: i32) -> i32 {
        self.kmap.get(&KeyModifiers::new(key, modifiers)).copied().unwrap_or(0)
    }

    pub fn get_key_map(&self) -> &BTreeMap<KeyModifiers, i32> {
        &self.kmap
    }
}
