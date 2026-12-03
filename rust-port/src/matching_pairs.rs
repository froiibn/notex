use std::{cell::RefCell, collections::HashMap, ffi::CString, io, ops::Range};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{VK_BACK, VK_DELETE},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{SendMessageW, WM_CHAR, WM_KEYDOWN, WM_NCDESTROY, WM_UNICHAR},
    },
};

use crate::{editor::Editor, macros};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub parentheses: bool,
    pub brackets: bool,
    pub braces: bool,
    pub single_quotes: bool,
    pub double_quotes: bool,
    pub tags: bool,
    pub custom: [Option<(char, char)>; 3],
}

const SUBCLASS_ID: usize = 1;
const SCI_INSERTTEXT: u32 = 2003;
const SCI_GETCHARAT: u32 = 2007;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETANCHOR: u32 = 2009;
const SCI_GOTOPOS: u32 = 2025;
const SCI_GETENDSTYLED: u32 = 2028;
const SCI_GETSTYLEINDEXAT: u32 = 2038;
const SCI_GETTEXTRANGEFULL: u32 = 2039;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETREADONLY: u32 = 2140;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_CALLTIPCANCEL: u32 = 2201;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETDOCPOINTER: u32 = 2358;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_DELETERANGE: u32 = 2645;
const SCI_GETUNDOCURRENT: u32 = 2798;
const SCI_COLOURISE: u32 = 4003;
const MAX_TAG_SCAN: isize = 64 * 1024;
const MAX_TRACKED: usize = 1024;

thread_local! {
    static VIEWS: RefCell<HashMap<HWND, State>> = RefCell::new(HashMap::new());
}

struct State {
    settings: Settings,
    language: isize,
    high_surrogate: Option<u16>,
    tracked: Vec<Tracked>,
    version: Version,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Version {
    document: isize,
    length: isize,
    undo: isize,
}

#[derive(Clone, Copy)]
struct Tracked {
    open: char,
    close: char,
    opening: isize,
    closing: isize,
}

impl Tracked {
    fn update(&mut self, edited: &Range<isize>, inserted: isize) -> bool {
        let move_position = |position: isize, width: usize| {
            if position + width as isize <= edited.start {
                Some(position)
            } else if position >= edited.end {
                Some(position + inserted - (edited.end - edited.start))
            } else {
                None
            }
        };
        if let (Some(opening), Some(closing)) = (
            move_position(self.opening, self.open.len_utf8()),
            move_position(self.closing, self.close.len_utf8()),
        ) {
            self.opening = opening;
            self.closing = closing;
            true
        } else {
            false
        }
    }
}

impl Settings {
    fn active(self) -> bool {
        self.parentheses
            || self.brackets
            || self.braces
            || self.single_quotes
            || self.double_quotes
            || self.tags
            || self.custom.iter().any(Option::is_some)
    }

    fn pair(self, key: char, previous: u8, next: u8, at_end: bool) -> Option<(char, bool)> {
        let previous_blank = previous == 0 || blank(previous);
        let next_blank = at_end || blank(next);
        if next_blank
            && let Some((_, close)) =
                self.custom.iter().flatten().find(|&&(open, close)| {
                    open == key && !open.is_control() && !close.is_control()
                })
        {
            // Legacy custom pairs are ASCII and insert without overtyping.
            // Keep overtyping for Unicode pairs authored in notex.
            return Some((*close, !key.is_ascii() || !close.is_ascii()));
        }
        let next_closer = matches!(next, b')' | b']' | b'}');
        let previous_opener = matches!(previous, b'(' | b'[' | b'{');
        let bracket_context = next_blank || next_closer;
        let quote_context = (previous_blank && bracket_context)
            || (previous_opener && next_blank)
            || matches!((previous, next), (b'(', b')') | (b'[', b']') | (b'{', b'}'));
        match key {
            '(' if self.parentheses && bracket_context => Some((')', true)),
            '[' if self.brackets && bracket_context => Some((']', true)),
            '{' if self.braces && bracket_context => Some(('}', true)),
            '\'' if self.single_quotes && quote_context => Some(('\'', true)),
            '"' if self.double_quotes && quote_context => Some(('"', true)),
            _ => None,
        }
    }
}

pub fn configure(editor: &Editor, settings: Settings, lang_id: isize) -> io::Result<()> {
    let window = editor.hwnd();
    if !settings.active() {
        unsafe { RemoveWindowSubclass(window, Some(editor_proc), SUBCLASS_ID) };
        VIEWS.with_borrow_mut(|views| views.remove(&window));
        return Ok(());
    }
    if unsafe { SetWindowSubclass(window, Some(editor_proc), SUBCLASS_ID, 0) } == 0 {
        return Err(io::Error::other(
            "Could not configure automatic matching pairs",
        ));
    }
    VIEWS.with_borrow_mut(|views| {
        if views
            .get(&window)
            .is_none_or(|state| state.settings != settings || state.language != lang_id)
        {
            views.insert(
                window,
                State {
                    settings,
                    language: lang_id,
                    high_surrogate: None,
                    tracked: Vec::new(),
                    version: Version::default(),
                },
            );
        }
    });
    Ok(())
}

#[derive(Clone, Copy)]
enum Input {
    Character(char),
    Backspace,
    Delete,
}

fn input(window: HWND, message: u32, key: usize) -> Option<Input> {
    match message {
        WM_KEYDOWN if key == usize::from(VK_BACK) => Some(Input::Backspace),
        WM_KEYDOWN if key == usize::from(VK_DELETE) => Some(Input::Delete),
        WM_UNICHAR if key != 0xffff => char::from_u32(u32::try_from(key).ok()?)
            .filter(|key| !key.is_control())
            .map(Input::Character),
        WM_CHAR => {
            let unit = u16::try_from(key).ok()?;
            let high = VIEWS.with_borrow_mut(|views| {
                let state = views.get_mut(&window)?;
                if (0xd800..=0xdbff).contains(&unit) {
                    state.high_surrogate = Some(unit);
                    return None;
                }
                state.high_surrogate.take()
            });
            let character = if (0xdc00..=0xdfff).contains(&unit) {
                char::decode_utf16([high?, unit]).next()?.ok()
            } else {
                char::from_u32(u32::from(unit))
            }?;
            (!character.is_control()).then_some(Input::Character(character))
        }
        _ => None,
    }
}

unsafe extern "system" fn editor_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        VIEWS.with_borrow_mut(|views| views.remove(&window));
        unsafe { RemoveWindowSubclass(window, Some(editor_proc), subclass) };
    }
    if message == SCI_SETDOCPOINTER {
        VIEWS.with_borrow_mut(|views| {
            if let Some(state) = views.get_mut(&window) {
                state.high_surrogate = None;
                state.tracked.clear();
            }
        });
    }
    let next = || unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let Some(input) = input(window, message, wparam) else {
        return next();
    };
    let view = View(window);
    if view.get(SCI_GETREADONLY, 0) != 0
        || view.get(SCI_GETSELECTIONS, 0) != 1
        || matches!(macros::status(), 1 | 3)
    {
        return next();
    }
    let before = view.version();
    let Some((settings, language, mut tracked)) = VIEWS.with_borrow_mut(|views| {
        let state = views.get_mut(&window)?;
        if state.version != before {
            state.tracked.clear();
        }
        Some((
            state.settings,
            state.language,
            std::mem::take(&mut state.tracked),
        ))
    }) else {
        return next();
    };
    let caret = view.get(SCI_GETCURRENTPOS, 0);
    let anchor = view.get(SCI_GETANCHOR, 0);
    let selection = caret.min(anchor)..caret.max(anchor);
    let mut grouped = false;
    let result = if let Input::Character(key) = input {
        let overtype = selection
            .is_empty()
            .then(|| view.closer(&tracked, caret, key))
            .flatten();
        if let Some(index) = overtype {
            let pair = tracked.remove(index);
            let width = key.len_utf8() as isize;
            if pair.closing != caret {
                // In the original behavior, spaces before the generated
                // closer stay after the newly typed closer.
                view.send(SCI_BEGINUNDOACTION, 0, 0);
                grouped = true;
                view.insert_character(caret, key);
                view.send(SCI_DELETERANGE, pair.closing + width, width);
                tracked.retain_mut(|item| {
                    item.update(&(caret..caret), width)
                        && item.update(&(pair.closing + width..pair.closing + 2 * width), 0)
                });
            }
            view.send(SCI_GOTOPOS, pair.closing + width, 0);
            if key == ')' {
                view.send(SCI_CALLTIPCANCEL, 0, 0);
            }
            0
        } else {
            let previous = view.byte(selection.start - 1);
            let next_byte = view.byte(selection.end);
            let pair = settings.pair(key, previous, next_byte, selection.end == before.length);
            let tag = key == '>' && settings.tags && matches!(language, 8 | 9);
            if pair.is_some() || tag {
                view.send(SCI_BEGINUNDOACTION, 0, 0);
                grouped = true;
            }
            let result = next();
            let after = view.version();
            let end = view.get(SCI_GETCURRENTPOS, 0);
            let width = key.len_utf8() as isize;
            if after != before || end != caret || !selection.is_empty() {
                if end == selection.start + width
                    && after.length == before.length - (selection.end - selection.start) + width
                {
                    tracked.retain_mut(|pair| pair.update(&selection, width));
                } else {
                    tracked.clear();
                }
                if view.character_at(end - width, key) {
                    if let Some((close, track)) = pair {
                        let close_width = close.len_utf8() as isize;
                        view.insert_character(end, close);
                        tracked.retain_mut(|pair| pair.update(&(end..end), close_width));
                        if track {
                            if tracked.len() == MAX_TRACKED {
                                tracked.remove(0);
                            }
                            tracked.push(Tracked {
                                open: key,
                                close,
                                opening: end - width,
                                closing: end,
                            });
                        }
                    } else if tag && let Some(closing) = view.end_tag(end, language == 8) {
                        view.insert(end, &closing);
                        tracked.retain_mut(|pair| {
                            pair.update(&(end..end), closing.as_bytes().len() as isize)
                        });
                    }
                }
            }
            result
        }
    } else {
        let result = next();
        let after = view.version();
        if after != before {
            let removed = before.length - after.length;
            let end = view.get(SCI_GETCURRENTPOS, 0);
            let deleted = if selection.is_empty() {
                match input {
                    Input::Backspace if end == caret - removed => Some(end..caret),
                    Input::Delete if end == caret => Some(caret..caret + removed),
                    _ => None,
                }
            } else {
                (end == selection.start && removed == selection.end - selection.start)
                    .then_some(selection)
            };
            if let Some(deleted) = deleted.filter(|_| removed > 0) {
                tracked.retain_mut(|pair| pair.update(&deleted, 0));
            } else {
                tracked.clear();
            }
        }
        result
    };
    if grouped {
        view.send(SCI_ENDUNDOACTION, 0, 0);
    }
    let version = view.version();
    VIEWS.with_borrow_mut(|views| {
        if let Some(state) = views.get_mut(&window)
            && state.settings == settings
            && state.language == language
        {
            state.version = version;
            state.tracked = tracked;
        }
    });
    result
}

#[derive(Clone, Copy)]
struct View(HWND);

impl View {
    fn version(self) -> Version {
        Version {
            document: self.get(SCI_GETDOCPOINTER, 0),
            length: self.get(SCI_GETTEXTLENGTH, 0),
            undo: self.get(SCI_GETUNDOCURRENT, 0),
        }
    }

    fn closer(self, tracked: &[Tracked], position: isize, key: char) -> Option<usize> {
        if matches!(key, '\'' | '"') && self.escaped(position) {
            return None;
        }
        let line = self.get(SCI_LINEFROMPOSITION, position);
        tracked.iter().enumerate().rev().find_map(|(index, pair)| {
            (pair.close == key
                && pair.opening < position
                && pair.closing >= position
                && self.get(SCI_LINEFROMPOSITION, pair.opening) == line
                && self.get(SCI_LINEFROMPOSITION, pair.closing) == line
                && self.character_at(pair.opening, pair.open)
                && self.character_at(pair.closing, pair.close)
                && (position..pair.closing).all(|offset| self.byte(offset) == b' '))
            .then_some(index)
        })
    }

    fn escaped(self, position: isize) -> bool {
        (0..position)
            .rev()
            .take_while(|&offset| self.byte(offset) == b'\\')
            .count()
            % 2
            != 0
    }

    fn end_tag(self, end: isize, html: bool) -> Option<CString> {
        let styled = self.get(SCI_GETENDSTYLED, 0);
        if styled < end {
            self.send(SCI_COLOURISE, styled, end);
        }
        let start = (end - MAX_TAG_SCAN).max(0);
        let bytes = self.range(start, end);
        let candidate = opening_tag(&bytes, html, |offset| {
            // Only the initial '<' must have a tag style. Lexilla may style
            // the terminal '>' of an unknown HTML tag as ordinary text.
            matches!(
                self.get(SCI_GETSTYLEINDEXAT, start + offset as isize),
                1 | 2
            )
        })?;
        let close = format!("</{candidate}>");
        let following_end = end + close.len() as isize;
        if following_end <= self.get(SCI_GETTEXTLENGTH, 0) {
            let next = self.range(end, following_end);
            if if html {
                next.eq_ignore_ascii_case(close.as_bytes())
            } else {
                next == close.as_bytes()
            } {
                return None;
            }
        }
        CString::new(close).ok()
    }

    fn range(self, start: isize, end: isize) -> Vec<u8> {
        let length = (end - start) as usize;
        let mut bytes = vec![0; length + 1];
        let range = TextRange {
            start,
            end,
            text: bytes.as_mut_ptr(),
        };
        self.send(SCI_GETTEXTRANGEFULL, 0, (&raw const range) as isize);
        bytes.truncate(length);
        bytes
    }

    fn character_at(self, position: isize, character: char) -> bool {
        position >= 0
            && character
                .encode_utf8(&mut [0; 4])
                .bytes()
                .enumerate()
                .all(|(index, byte)| self.byte(position + index as isize) == byte)
    }

    fn insert_character(self, position: isize, character: char) {
        let mut bytes = [0; 5];
        character.encode_utf8(&mut bytes);
        self.send(SCI_INSERTTEXT, position, bytes.as_ptr() as isize);
    }

    fn insert(self, position: isize, text: &CString) {
        self.send(SCI_INSERTTEXT, position, text.as_ptr() as isize);
    }

    fn byte(self, position: isize) -> u8 {
        self.get(SCI_GETCHARAT, position) as u8
    }

    fn get(self, message: u32, wparam: isize) -> isize {
        self.send(message, wparam, 0)
    }

    fn send(self, message: u32, wparam: isize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.0, message, wparam as usize, lparam) }
    }
}

fn blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn opening_tag(bytes: &[u8], html: bool, is_tag_start: impl Fn(usize) -> bool) -> Option<&str> {
    let mut open = None;
    let mut quote = None;
    let (&b'>', prefix) = bytes.split_last()? else {
        return None;
    };
    for (index, &byte) in prefix.iter().enumerate() {
        match (quote, byte) {
            (Some(active), byte) if active == byte => quote = None,
            (Some(_), _) => {}
            (None, b'\'' | b'"') if open.is_some() => quote = Some(byte),
            (None, b'<') if is_tag_start(index) => open = Some(index),
            (None, b'>') => open = None,
            _ => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    let tag = std::str::from_utf8(&prefix[open? + 1..]).ok()?.trim_end();
    if tag.ends_with('/') {
        return None;
    }
    let name = tag.split_ascii_whitespace().next()?;
    if !name
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | ':'))
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
        || (html
            && [
                "area", "base", "br", "col", "embed", "hr", "img", "input", "keygen", "link",
                "meta", "param", "source", "track", "wbr",
            ]
            .iter()
            .any(|void| name.eq_ignore_ascii_case(void)))
    {
        return None;
    }
    Some(name)
}

#[repr(C)]
struct TextRange {
    start: isize,
    end: isize,
    text: *mut u8,
}
