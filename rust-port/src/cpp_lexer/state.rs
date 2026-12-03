//! C-family line and macro state derived from LexCPP.cxx and SparseState.h.
//! See lexilla/License.txt for the upstream licensing terms.

use std::collections::BTreeMap;
use std::ffi::c_void;

use super::{Definition, INACTIVE, Symbols, space_or_tab};

#[derive(Clone, Copy)]
pub(super) struct Interpolation {
    pub state: i32,
    pub braces: i32,
}

#[derive(Clone, Copy)]
pub(super) struct Conditional {
    level: i32,
    inactive: u32,
    taken: u32,
}

impl Default for Conditional {
    fn default() -> Self {
        Self {
            level: -1,
            inactive: 0,
            taken: 0,
        }
    }
}

impl Conditional {
    pub fn valid(&self) -> bool {
        (0..31).contains(&self.level)
    }

    fn bit(&self) -> u32 {
        1 << self.level
    }

    pub fn activity(&self) -> i32 {
        if self.inactive == 0 { 0 } else { INACTIVE }
    }

    pub fn taken(&self) -> bool {
        self.taken & self.bit() != 0
    }

    pub fn start(&mut self, active: bool) {
        self.level += 1;
        if self.valid() {
            let bit = self.bit();
            if active {
                self.inactive &= !bit;
                self.taken |= bit;
            } else {
                self.inactive |= bit;
                self.taken &= !bit;
            }
        }
    }

    pub fn end(&mut self) {
        if self.valid() {
            let mask = !self.bit();
            self.inactive &= mask;
            self.taken &= mask;
        }
        self.level -= 1;
    }

    pub fn invert(&mut self) {
        let bit = self.bit();
        self.inactive ^= bit;
        self.taken |= bit;
    }
}

struct MacroChange {
    line: isize,
    name: Vec<u8>,
    definition: Option<Definition>,
}

impl MacroChange {
    fn apply(&self, symbols: &mut Symbols) {
        if let Some(definition) = &self.definition {
            symbols.insert(self.name.clone(), definition.clone());
        } else {
            symbols.remove(&self.name);
        }
    }
}

#[derive(Default)]
pub(super) struct RawLines(Vec<(isize, Vec<u8>)>);

impl RawLines {
    pub fn set(&mut self, line: isize, value: &[u8]) {
        self.0
            .truncate(self.0.partition_point(|entry| entry.0 < line));
        if self.0.last().is_none_or(|entry| entry.1 != value) {
            self.0.push((line, value.to_vec()));
        }
    }

    pub fn at(&self, line: isize) -> Vec<u8> {
        let end = self.0.partition_point(|entry| entry.0 <= line);
        self.0[..end]
            .last()
            .map_or_else(Vec::new, |entry| entry.1.clone())
    }

    pub fn merge(&mut self, start: isize, end: isize, next: RawLines) -> bool {
        self.0
            .truncate(self.0.partition_point(|entry| entry.0 <= end));
        let start = self.0.partition_point(|entry| entry.0 < start);
        if self.0[start..] == next.0 {
            return false;
        }
        let removed = start != self.0.len();
        self.0.truncate(start);
        let duplicate_boundary = self
            .0
            .last()
            .zip(next.0.first())
            .is_some_and(|(last, first)| last.1 == first.1);
        let added = next.0.len() > usize::from(duplicate_boundary);
        self.0
            .extend(next.0.into_iter().skip(usize::from(duplicate_boundary)));
        removed || added
    }
}

#[derive(Default)]
pub(super) struct State {
    initial_macros: Symbols,
    history: Vec<MacroChange>,
    conditionals: Vec<Conditional>,
    pub raw: RawLines,
    pub interpolation: BTreeMap<isize, Vec<Interpolation>>,
}

impl State {
    pub fn begin_macros(&mut self, line: isize, updates: bool) -> (Symbols, bool) {
        if !updates {
            self.history.clear();
        }
        let unchanged = self.history.partition_point(|change| change.line < line);
        let changed = unchanged != self.history.len();
        self.history.truncate(unchanged);
        let mut symbols = self.initial_macros.clone();
        for change in &self.history {
            change.apply(&mut symbols);
        }
        (symbols, changed)
    }

    pub fn change_macro(
        &mut self,
        line: isize,
        name: Vec<u8>,
        definition: Option<Definition>,
        symbols: &mut Symbols,
    ) {
        let change = MacroChange {
            line,
            name,
            definition,
        };
        change.apply(symbols);
        self.history.push(change);
    }

    pub fn conditional(&self, line: isize) -> Conditional {
        if line > 0 {
            self.conditionals
                .get(line as usize)
                .copied()
                .unwrap_or_default()
        } else {
            Conditional::default()
        }
    }

    pub fn set_conditional(&mut self, line: isize, state: Conditional) {
        let line = line as usize;
        self.conditionals.resize(line + 1, Conditional::default());
        self.conditionals[line] = state;
    }
}

pub(super) fn parse_macro(input: &[u8], separators: &[u8]) -> (Vec<u8>, Definition) {
    let skip = input.iter().take_while(|&&b| space_or_tab(b)).count();
    let input = &input[skip..];
    let Some(split) = input.iter().position(|b| separators.contains(b)) else {
        return (
            input.to_vec(),
            Definition {
                value: b"1".to_vec(),
                arguments: Vec::new(),
            },
        );
    };
    let name = input[..split].to_vec();
    let rest = &input[split + 1..];
    let (value, arguments) = if input[split] == b'(' {
        if let Some(close) = rest.iter().position(|&byte| byte == b')') {
            let body = &rest[close + 1..];
            let skip = usize::from(body.first().is_some_and(|b| separators.contains(b)));
            (&body[skip..], &rest[..close])
        } else {
            ([].as_slice(), [].as_slice())
        }
    } else {
        (rest, [].as_slice())
    };
    (
        name,
        Definition {
            value: value.to_vec(),
            arguments: arguments.to_vec(),
        },
    )
}

#[unsafe(no_mangle)]
extern "C-unwind" fn notex_cpp_create() -> *mut c_void {
    Box::into_raw(Box::<State>::default()).cast()
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cpp_release(state: *mut State) {
    // The adapter releases each pointer returned by notex_cpp_create once.
    drop(unsafe { Box::from_raw(state) });
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cpp_clear_macros(state: *mut State) {
    unsafe { &mut *state }.initial_macros.clear();
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cpp_add_macro(state: *mut State, text: *const u8, size: usize) {
    let state = unsafe { &mut *state };
    let word = unsafe { std::slice::from_raw_parts(text, size) };
    let (name, definition) = parse_macro(word, b"(=");
    state.initial_macros.insert(name, definition);
}
