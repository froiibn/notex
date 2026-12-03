use std::{collections::BTreeMap, ffi::CStr, io};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::VK_RETURN,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{SendMessageW, WM_CHAR, WM_KEYDOWN, WM_NCDESTROY, WM_UNICHAR},
    },
};

use crate::{editor::Editor, macros};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Mode {
    None = 0,
    #[default]
    Advanced = 1,
    Basic = 2,
}

const SUBCLASS_ID: usize = 1;
const MODE_MASK: usize = 3;
const MAX_SYNTAX_LINE_BYTES: usize = 64 * 1024;

// Scintilla messages and lexer style IDs come from the vendored headers.
const SCI_GETCHARAT: u32 = 2007;
const SCI_GETENDSTYLED: u32 = 2028;
const SCI_GETEOLMODE: u32 = 2030;
const SCI_GETSTYLEINDEXAT: u32 = 2038;
const SCI_INSERTTEXT: u32 = 2003;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETTABWIDTH: u32 = 2121;
const SCI_SETLINEINDENTATION: u32 = 2126;
const SCI_GETLINEINDENTATION: u32 = 2127;
const SCI_GETLINEINDENTPOSITION: u32 = 2128;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETREADONLY: u32 = 2140;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_GETTEXTLENGTH: u32 = 2183;
const SCI_NEWLINE: u32 = 2329;
const SCI_GETRANGEPOINTER: u32 = 2643;
const SCI_GETSEARCHFLAGS: u32 = 2199;
const SCI_SETSEARCHFLAGS: u32 = 2198;
const SCI_GETTARGETSTART: u32 = 2191;
const SCI_GETTARGETEND: u32 = 2193;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCI_SEARCHINTARGET: u32 = 2197;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_SETSELECTIONNCARET: u32 = 2576;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_SETSELECTIONNANCHOR: u32 = 2578;
const SCI_GETSELECTIONNANCHOR: u32 = 2579;
const SCI_COLOURISE: u32 = 4003;

/// Configure a live pane after its language or indentation mode changes.
/// Whitespace and EOL policy is read directly from its Scintilla document.
pub fn configure(editor: &Editor, mode: Mode, lang_id: isize) -> io::Result<()> {
    let language = usize::try_from(lang_id).unwrap_or(0);
    let data = (language << 2) | mode as usize;
    if unsafe { SetWindowSubclass(editor.hwnd(), Some(editor_proc), SUBCLASS_ID, data) } == 0 {
        return Err(io::Error::other(
            "Could not configure automatic indentation",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Rules {
    Basic,
    Python,
    Curly { single_statement: bool },
}

impl Rules {
    fn new(mode: usize, language: usize) -> Self {
        if mode == Mode::Basic as usize {
            return Self::Basic;
        }
        // Language IDs match LangType in Notepad_plus_msgs.h.
        match language {
            22 => Self::Python,
            21 | 53 | 57 | 81 | 86 => Self::Curly {
                single_statement: false,
            },
            1..=6 | 19 | 20 | 55 | 58 | 64 | 85 | 90 => Self::Curly {
                single_statement: true,
            },
            _ => Self::Basic,
        }
    }
}

#[derive(Clone, Copy)]
enum Input {
    NewLine,
    Brace(u8),
}

impl Input {
    fn of(message: u32, key: usize, rules: Rules) -> Option<Self> {
        match (message, key) {
            (SCI_NEWLINE, _) => Some(Self::NewLine),
            (WM_KEYDOWN, key) if key == usize::from(VK_RETURN) => Some(Self::NewLine),
            (WM_CHAR | WM_UNICHAR, 10 | 13) => Some(Self::NewLine),
            (WM_CHAR | WM_UNICHAR, 123 | 125) if matches!(rules, Rules::Curly { .. }) => {
                Some(Self::Brace(key as u8))
            }
            _ => None,
        }
    }
}

unsafe extern "system" fn editor_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(editor_proc), subclass) };
    }
    let next = || unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let mode = data & MODE_MASK;
    if mode == Mode::None as usize {
        return next();
    }
    let rules = Rules::new(mode, data >> 2);
    let Some(input) = Input::of(message, wparam, rules) else {
        return next();
    };
    let view = View(window);
    if view.get(SCI_GETREADONLY, 0) != 0 || matches!(macros::status(), 1 | 3) {
        return next();
    }

    // Scintilla normally coalesces plain typing. Explicitly grouping here
    // keeps both the key's edit and its indentation in a single undo step.
    let before = view.selections();
    let length = view.get(SCI_GETTEXTLENGTH, 0);
    view.send(SCI_BEGINUNDOACTION, 0, 0);
    let result = next();
    let after = view.selections();
    if view.get(SCI_GETTEXTLENGTH, 0) != length || before != after {
        view.apply(input, rules, &after);
    }
    view.send(SCI_ENDUNDOACTION, 0, 0);
    result
}

#[derive(Clone, Copy)]
struct View(HWND);

#[derive(Default)]
struct Indentation {
    columns: isize,
    split_braces: Option<isize>,
    carets: Vec<usize>,
}

impl View {
    fn apply(self, input: Input, rules: Rules, selections: &[(isize, isize)]) {
        let unit = self.get(SCI_GETTABWIDTH, 0).max(1);
        let eol = self.eol();
        let mut changes: BTreeMap<isize, Indentation> = BTreeMap::new();
        for (selection, &(caret, anchor)) in selections.iter().enumerate() {
            if caret != anchor {
                continue;
            }
            let line = self.get(SCI_LINEFROMPOSITION, caret);
            match input {
                Input::NewLine if self.follows_newline(line, caret, eol) => {
                    if let Some(change) = self.newline(line, rules, unit) {
                        changes.entry(line).or_insert(change).carets.push(selection);
                    }
                }
                Input::Brace(brace) if caret > 0 && self.byte(caret - 1) == brace => {
                    if let Some(columns) = self.brace(line, caret - 1, brace, unit) {
                        changes.entry(line).or_default().columns = columns;
                    }
                }
                _ => {}
            }
        }

        for (line, change) in changes.into_iter().rev() {
            if let Some(columns) = change.split_braces {
                self.send(SCI_INSERTTEXT, self.start(line), eol.as_ptr() as isize);
                self.set_indent(line + 1, columns);
            }
            self.set_indent(line, change.columns);
            let end = self.get(SCI_GETLINEINDENTPOSITION, line);
            for selection in change.carets {
                self.send(SCI_SETSELECTIONNANCHOR, selection as isize, end);
                self.send(SCI_SETSELECTIONNCARET, selection as isize, end);
            }
        }
    }

    fn newline(self, line: isize, rules: Rules, unit: isize) -> Option<Indentation> {
        let previous = line - 1;
        let start = self.start(previous);
        let end = self.end(previous);
        // Enter at the beginning of a line creates a blank above it and
        // leaves the existing content and its indentation intact.
        if start == end {
            return None;
        }
        let base = self.indent(previous);
        let mut change = Indentation {
            columns: base,
            ..Default::default()
        };
        match rules {
            Rules::Basic => {}
            Rules::Python => {
                if self
                    .search_line(previous, c":[ \t]*(#|$)")
                    .is_some_and(|(position, _)| {
                        self.ensure_styled(end);
                        self.style(position) == 10 // SCE_P_OPERATOR
                    })
                {
                    change.columns += unit;
                }
            }
            Rules::Curly { single_statement } => {
                let next = self.byte(self.start(line));
                if self.byte(end - 1) == b'{' {
                    change.columns += unit;
                    if next == b'}' {
                        change.split_braces = Some(base);
                    }
                } else if next == b'{' {
                    return Some(change);
                } else if single_statement {
                    if self.is_condition(previous) {
                        change.columns += unit;
                    } else if base > 0 && previous > 0 && self.is_condition(previous - 1) {
                        change.columns = (base - unit).max(0);
                    }
                }
            }
        }
        (base != 0 || change.columns != 0 || change.split_braces.is_some()).then_some(change)
    }

    fn brace(self, line: isize, position: isize, brace: u8, unit: isize) -> Option<isize> {
        if brace == b'}' {
            let other = self.match_open_brace(position)?;
            let matched_line = self.get(SCI_LINEFROMPOSITION, other);
            return (matched_line != line).then(|| self.indent(matched_line));
        } else if (self.start(line).max(1)..position)
            .all(|offset| matches!(self.byte(offset), b' ' | b'\t'))
        {
            for previous in (0..line).rev() {
                if self.start(previous) == self.end(previous) {
                    continue;
                }
                let offset = self
                    .search_line(previous, c"[ \t]*\\{.*")
                    .is_some_and(|(_, end)| end == self.end(previous));
                return Some(self.indent(previous) + if offset { unit } else { 0 });
            }
            return Some(0);
        }
        None
    }

    fn selections(self) -> Vec<(isize, isize)> {
        (0..self.get(SCI_GETSELECTIONS, 0))
            .map(|index| {
                (
                    self.get(SCI_GETSELECTIONNCARET, index),
                    self.get(SCI_GETSELECTIONNANCHOR, index),
                )
            })
            .collect()
    }

    fn eol(self) -> &'static CStr {
        match self.get(SCI_GETEOLMODE, 0) {
            1 => c"\r",
            2 => c"\n",
            _ => c"\r\n",
        }
    }

    fn follows_newline(self, line: isize, caret: isize, eol: &CStr) -> bool {
        let bytes = eol.to_bytes();
        line > 0
            && caret == self.start(line)
            && caret - self.end(line - 1) == bytes.len() as isize
            && bytes.iter().enumerate().all(|(index, &byte)| {
                self.byte(caret - bytes.len() as isize + index as isize) == byte
            })
    }

    fn start(self, line: isize) -> isize {
        self.get(SCI_POSITIONFROMLINE, line)
    }

    fn end(self, line: isize) -> isize {
        self.get(SCI_GETLINEENDPOSITION, line)
    }

    fn indent(self, line: isize) -> isize {
        self.get(SCI_GETLINEINDENTATION, line)
    }

    fn set_indent(self, line: isize, columns: isize) {
        if self.indent(line) != columns {
            self.send(SCI_SETLINEINDENTATION, line, columns);
        }
    }

    fn byte(self, position: isize) -> u8 {
        self.get(SCI_GETCHARAT, position) as u8
    }

    fn style(self, position: isize) -> u8 {
        self.get(SCI_GETSTYLEINDEXAT, position) as u8
    }

    fn ensure_styled(self, end: isize) {
        let styled = self.get(SCI_GETENDSTYLED, 0);
        if styled < end {
            self.send(SCI_COLOURISE, styled, end);
        }
    }

    fn is_condition(self, line: isize) -> bool {
        self.search_line(
            line,
            c"((else[ \t]+)?if|for|while)[ \t]*[(].*[)][ \t]*|else[ \t]*",
        )
        .is_some_and(|(_, end)| end == self.end(line))
    }

    fn search_line(self, line: isize, pattern: &CStr) -> Option<(isize, isize)> {
        let start = self.start(line);
        let end = self.end(line);
        if end <= start || end - start > MAX_SYNTAX_LINE_BYTES as isize {
            return None;
        }
        let flags = self.get(SCI_GETSEARCHFLAGS, 0);
        let original = (
            self.get(SCI_GETTARGETSTART, 0),
            self.get(SCI_GETTARGETEND, 0),
        );
        self.send(SCI_SETSEARCHFLAGS, 0x0060_0000, 0); // SCFIND_REGEXP | SCFIND_POSIX
        self.send(SCI_SETTARGETRANGE, start, end);
        let position = self.send(
            SCI_SEARCHINTARGET,
            pattern.to_bytes().len() as isize,
            pattern.as_ptr() as isize,
        );
        let end = self.get(SCI_GETTARGETEND, 0);
        self.send(SCI_SETTARGETRANGE, original.0, original.1);
        self.send(SCI_SETSEARCHFLAGS, flags, 0);
        (position >= 0).then_some((position, end))
    }

    fn match_open_brace(self, position: isize) -> Option<isize> {
        if position <= 1 {
            return None;
        }
        let pointer = self.send(SCI_GETRANGEPOINTER, 0, position) as *const u8;
        if pointer.is_null() {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(pointer, position as usize) };
        let mut balance = 0;
        for (index, &byte) in bytes.iter().enumerate().rev() {
            match byte {
                b'{' if balance == 0 => return Some(index as isize),
                b'{' => balance -= 1,
                b'}' => balance += 1,
                _ => {}
            }
        }
        None
    }

    fn get(self, message: u32, wparam: isize) -> isize {
        self.send(message, wparam, 0)
    }

    fn send(self, message: u32, wparam: isize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.0, message, wparam as usize, lparam) }
    }
}
