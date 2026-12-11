//! User-defined language lexer ported from LexUser (GPL-2.0-or-later).
//! Owns configuration parsing, number syntax, nested-region history and folding.
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_void},
    sync::{Arc, Mutex, OnceLock},
};
use crate::lexlib::support;
use support::{Context, Source};
type Tokens = Vec<Vec<u8>>;
type Groups = Vec<Tokens>;
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE: i32 = 2;
const NUMBER: i32 = 3;
const OP: i32 = 12;
const FOLDER1: i32 = 13;
const FOLDER2: i32 = 14;
const FOLDERC: i32 = 15;
const DELIM: i32 = 16;
const ID: i32 = 24;
const MASKS: [i32; 15] = [
    0x2000000, 0x40000, 0x80000, 0x100000, 0x200000, 0x400000, 0x800000, 0x400, 0x800, 0x1000,
    0x2000, 0x4000, 0x8000, 0x10000, 0x20000,
];
const STYLES: [i32; 15] = [
    OP, FOLDER2, FOLDER2, FOLDER2, FOLDERC, FOLDERC, FOLDERC, 4, 5, 6, 7, 8, 9, 10, 11,
];
const FOLDS: [i32; 15] = [0, 1, 2, 3, 1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0];
const BWMASK: i32 = 0x2fffc00;
// The native adapter's callbacks, now over the Rust lexer runtime: a source is
// an `Accessor`, a word list set an array of `*const WordList`.
unsafe fn notex_user_property(source: *mut c_void, key: *const c_char) -> *const c_char {
    let source = unsafe { &*source.cast::<crate::lexlib::accessor::Accessor>() };
    let key = unsafe { CStr::from_ptr(key) }.to_bytes();
    source.props().map_or(c"".as_ptr(), |props| props.get_terminated(key))
}
unsafe fn user_words<'a>(words: *const c_void, slot: usize) -> &'a crate::lexlib::word_list::WordList {
    unsafe { &**words.cast::<*const crate::lexlib::word_list::WordList>().add(slot) }
}
unsafe fn notex_user_word_count(words: *const c_void, slot: usize) -> i32 {
    unsafe { user_words(words, slot) }.length()
}
unsafe fn notex_user_word_at(words: *const c_void, slot: usize, index: i32) -> *const c_char {
    // Words are stored NUL-terminated, as `WordList::WordAt` returns them.
    unsafe { user_words(words, slot) }.word_at(index as usize).as_ptr().cast()
}
fn property(source: Source, key: &str) -> Vec<u8> {
    let key = CString::new(key).unwrap();
    let p = unsafe { notex_user_property(source.0, key.as_ptr()) };
    if p.is_null() {
        Vec::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_bytes().to_vec()
    }
}
fn white(ch: i32) -> bool {
    ch > 0 && ch < 0x21
}
fn upper(ch: i32) -> i32 {
    if (97..=122).contains(&ch) {
        ch - 32
    } else {
        ch
    }
}
fn equal(a: i32, b: i32, ignore: bool) -> bool {
    if ignore { upper(a) == upper(b) } else { a == b }
}
fn white2(ch: i32, next: i32, nl: &mut i32, exclude: u8) -> bool {
    if ch == 10 || (ch == 13 && next != 10) {
        *nl += 1;
    }
    if exclude == 8 {
        matches!(ch, 9 | 32)
    } else {
        white(ch)
    }
}
fn subgroup(text: &[u8], mut group: bool) -> Groups {
    if text.is_empty() {
        return Vec::new();
    }
    let mut start = 0;
    let mut end = text.len();
    if text.starts_with(b"((") {
        start = 2;
        group = true;
    }
    if text.ends_with(b"))") {
        end -= 2;
    }
    if !group {
        return vec![vec![text.to_vec()]];
    }
    let mut tokens = Vec::new();
    for token in text[start.min(end)..end].split(|&ch| ch == b' ') {
        if token == b"EOL" {
            tokens.extend([b"\r\n".to_vec(), b"\n".to_vec(), b"\r".to_vec()]);
        } else if !token.is_empty() {
            tokens.push(token.to_vec());
        }
    }
    if tokens.is_empty() {
        Vec::new()
    } else {
        vec![tokens]
    }
}
fn generate(text: &[u8], prefix: usize, minimum: usize) -> Groups {
    let key = format!("{prefix:02}").into_bytes();
    let mut result = Vec::new();
    let mut buffer = Vec::new();
    let (mut copy, mut in_group) = (false, false);
    let mut i = 0;
    while i < text.len() {
        if copy && !in_group && text[i] == b' ' {
            result.extend(subgroup(&buffer, in_group));
            buffer.clear();
            copy = false;
        }
        let offset = if text[i] == b' ' { i + 1 } else { i };
        if (i == 0 || text[i] == b' ')
            && text.get(offset..offset + 2) == Some(key.as_slice())
            && text.get(offset + 2) != Some(&b' ')
        {
            i = if i == 0 && text[0] == b' ' {
                2
            } else {
                offset + 2
            };
            copy = true;
            if i >= text.len() {
                break;
            }
            if text[i] == b' ' {
                i += 1;
                continue;
            }
            if text.get(i..i + 2) == Some(b"((") {
                in_group = true;
            }
        }
        if in_group && text.get(i..i + 2) == Some(b"))") {
            in_group = false;
        }
        if copy {
            buffer.push(text[i]);
        }
        i += 1;
    }
    if !text.is_empty() {
        result.extend(subgroup(&buffer, in_group));
    }
    result.resize_with(result.len().max(minimum), Vec::new);
    result
}
#[derive(Default)]
struct Config {
    open: [Groups; 8],
    escape: [Groups; 8],
    close: [Groups; 8],
    line_open: Groups,
    line_continue: Groups,
    line_close: Groups,
    comment_open: Groups,
    comment_close: Groups,
    operators: Groups,
    folders: [Groups; 3],
    numbers: [Tokens; 10],
}
impl Config {
    fn new(source: Source) -> Self {
        let mut cfg = Self::default();
        let comments = property(source, "userDefine.comments");
        let delimiters = property(source, "userDefine.delimiters");
        cfg.line_open = generate(&comments, 0, 0);
        cfg.line_continue = generate(&comments, 1, cfg.line_open.len());
        cfg.line_close = generate(&comments, 2, cfg.line_open.len());
        cfg.comment_open = generate(&comments, 3, 0);
        cfg.comment_close = generate(&comments, 4, cfg.comment_open.len());
        for n in 0..8 {
            cfg.open[n] = generate(&delimiters, n * 3, 0);
            cfg.escape[n] = generate(&delimiters, n * 3 + 1, cfg.open[n].len());
            cfg.close[n] = generate(&delimiters, n * 3 + 2, cfg.open[n].len());
        }
        cfg.operators = subgroup(&property(source, "userDefine.operators1"), true);
        for (n, key) in ["Open", "Middle", "Close"].iter().enumerate() {
            cfg.folders[n] = subgroup(
                &property(source, &format!("userDefine.foldersInCode1{key}")),
                true,
            );
        }
        for (n, key) in [
            "numberPrefix1",
            "numberPrefix2",
            "numberExtras1",
            "numberExtras2",
            "numberSuffix1",
            "numberSuffix2",
            "numberRange",
        ]
        .iter()
        .enumerate()
        {
            cfg.numbers[n] = property(source, &format!("userDefine.{key}"))
                .split(|&ch| ch == b' ')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_vec())
                .collect();
        }
        for (dst, src) in [(7, 0), (8, 1), (9, 3)] {
            cfg.numbers[dst] = cfg.numbers[src]
                .iter()
                .map(|s| {
                    let mut v = vec![b'-'];
                    v.extend(s);
                    v
                })
                .collect();
        }
        cfg
    }
    fn ends(&self) -> Vec<&Groups> {
        let mut out = vec![
            &self.operators,
            &self.line_open,
            &self.line_continue,
            &self.line_close,
            &self.comment_open,
            &self.comment_close,
            &self.folders[0],
            &self.folders[1],
            &self.folders[2],
        ];
        out.extend(self.close.iter());
        out
    }
    fn number_ends(&self, region: usize, mask: i32) -> Vec<&Groups> {
        let mut out = if region < 8 {
            vec![&self.close[region]]
        } else if region == 8 {
            vec![&self.comment_close]
        } else {
            // Line-comment closers are not number delimiters in the original.
            Vec::new()
        };
        for (n, open) in self.open.iter().enumerate() {
            if mask & (1 << n) != 0 {
                out.push(open);
            }
        }
        if mask & 0x100 != 0 {
            out.push(&self.comment_open);
        }
        if mask & 0x200 != 0 {
            out.push(&self.line_open);
        }
        if mask & 0x1000000 != 0 {
            out.push(&self.operators);
        }
        out
    }
}
fn matches(sc: &Context, text: &[u8], ignore: bool) -> bool {
    if ignore {
        text.iter().enumerate().all(|(index, &ch)| {
            let current = match index {
                0 => sc.ch,
                1 => sc.ch_next,
                _ => sc.relative(index as isize),
            };
            equal(ch as i32, current, true)
        })
    } else {
        sc.matches(text)
    }
}
fn forward(groups: &Groups, sc: &Context, ignore: bool) -> Option<(usize, usize)> {
    for (index, group) in groups.iter().enumerate() {
        for token in group {
            if matches(sc, token, ignore) {
                return Some((index, token.len()));
            }
        }
    }
    None
}
fn first_match(ends: &[&Groups], sc: &Context, ignore: bool, offset: isize) -> bool {
    // The original forward delimiter probe accepts the first matching byte.
    ends.iter()
        .flat_map(|g| g.iter())
        .flat_map(|g| g.iter())
        .any(|s| !s.is_empty() && equal(s[0] as i8 as i32, sc.relative(offset), ignore))
}
fn token_match(tokens: &Tokens, sc: &Context, ignore: bool, offset: isize) -> Option<usize> {
    tokens
        .iter()
        .find(|s| {
            s.iter()
                .enumerate()
                .all(|(i, &ch)| equal(ch as i32, sc.relative(offset + i as isize), ignore))
        })
        .map(Vec::len)
}
fn initial_token(tokens: &Tokens, sc: &Context, ignore: bool) -> Option<usize> {
    tokens
        .iter()
        .find(|text| matches(sc, text, ignore))
        .map(Vec::len)
}
fn number(cfg: &Config, ends: &[&Groups], sc: &Context, ignore: bool) -> Option<usize> {
    let mut dot = false;
    let (mut pre1, mut pre2, mut suf1, mut suf2, mut extra, mut range, mut exp, mut was_range) =
        (false, false, false, false, false, false, false, false);
    let mut offset = 0isize;
    let n = &cfg.numbers;
    if sc.ch == 46 {
        if (48..=57).contains(&sc.ch_next) {
            dot = true;
            offset = 2;
        }
    } else {
        let slot = if sc.ch == 45 { 8 } else { 1 };
        if let Some(size) = initial_token(&n[slot], sc, ignore) {
            if let Some(size2) = token_match(&n[2], sc, ignore, size as isize) {
                offset = (size + size2) as isize;
                pre2 = true;
                exp = true;
            } else if (48..=57).contains(&sc.relative(size as isize)) {
                offset = (size + 1) as isize;
                pre2 = true;
                exp = true;
            }
        }
        if !pre2
            && let Some(size) = initial_token(&n[if sc.ch == 45 { 7 } else { 0 }], sc, ignore)
                && (48..=57).contains(&sc.relative(size as isize)) {
                    offset = (size + 1) as isize;
                    pre1 = true;
                    pre2 = false;
                    exp = true;
                }
        if !pre1 && !pre2
            && let Some(size) = initial_token(&n[if sc.ch == 45 { 9 } else { 3 }], sc, ignore) {
                offset = size as isize;
                extra = true;
                exp = true;
            }
    }
    if offset == 0 {
        if (48..=57).contains(&sc.ch) {
            offset = 1;
        } else if matches!(sc.ch, 43 | 45)
            && (48..=57).contains(&sc.ch_next)
            && !(48..=57).contains(&sc.ch_prev)
        {
            offset = 2;
        }
        if offset == 0 {
            return None;
        }
    }
    loop {
        if white(sc.relative(offset))
            || first_match(&ends[..ends.len().min(12)], sc, ignore, offset)
        {
            return if extra && !suf1 {
                None
            } else {
                Some(offset as usize)
            };
        }
        if !range
            && let Some(skip) = token_match(&n[6], sc, ignore, offset) {
                if extra && !suf1 {
                    return None;
                }
                offset += skip as isize;
                suf1 = false;
                suf2 = false;
                dot = false;
                range = true;
                exp = false;
                extra = false;
                was_range = true;
                continue;
            }
        if suf2 {
            return None;
        }
        if pre2
            && let Some(skip) = token_match(&n[2], sc, ignore, offset) {
                offset += skip as isize;
                continue;
            }
        if !suf1 && !pre1 && !pre2 {
            if let Some(skip) = token_match(&n[4], sc, ignore, offset) {
                offset += skip as isize;
                extra = false;
                suf1 = true;
                continue;
            }
            if let Some(skip) = token_match(&n[3], sc, ignore, offset) {
                offset += skip as isize;
                extra = true;
                exp = true;
                continue;
            }
        }
        if !suf2
            && let Some(skip) = token_match(&n[5], sc, ignore, offset) {
                offset += skip as isize;
                suf2 = true;
                continue;
            }
        if was_range {
            if let Some(skip) = token_match(&n[1], sc, ignore, offset) {
                offset += skip as isize;
                exp = false;
                pre2 = true;
                continue;
            }
            if let Some(skip) = token_match(&n[0], sc, ignore, offset) {
                offset += skip as isize;
                exp = false;
                pre1 = true;
                continue;
            }
        }
        if (48..=57).contains(&sc.relative(offset)) {
            offset += 1;
            continue;
        }
        if !dot
            && sc.relative(offset) == 46
            && (48..=57).contains(&sc.relative(offset + 1))
            && ((48..=57).contains(&sc.relative(offset - 1)) || was_range)
        {
            offset += 2;
            dot = true;
            continue;
        }
        if !exp && upper(sc.relative(offset)) == 69 && (48..=57).contains(&sc.relative(offset - 1))
        {
            let next = sc.relative(offset + 1);
            let skip = if (48..=57).contains(&next) {
                1
            } else if matches!(next, 43 | 45) && (48..=57).contains(&sc.relative(offset + 2)) {
                2
            } else {
                0
            };
            if skip > 0 {
                offset += skip;
                pre2 = false;
                dot = false;
                exp = true;
                continue;
            }
        }
        return None;
    }
}

#[derive(Clone)]
struct Nested {
    position: usize,
    level: i32,
    index: isize,
    state: i32,
    close: bool,
}
#[derive(Default)]
struct Registry {
    configs: HashMap<i32, Arc<Config>>,
    nested: HashMap<i32, Vec<Nested>>,
}

pub(crate) fn forget_language(language: i32) {
    // UDL live editing creates temporary definitions. Their lexer properties
    // remain on the document, so a later lex can rebuild a discarded config.
    // Do not retain every intermediate definition for the process lifetime.
    if let Some(registry) = REGISTRY.get() {
        registry.lock().unwrap_or_else(|error| error.into_inner()).configs.remove(&language);
    }
}
static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

#[cfg(test)]
#[allow(dead_code)] // The standalone reference harness does not open UDL dialogs.
pub(crate) fn cached_configuration_count() -> usize {
    REGISTRY.get().map_or(0, |registry| registry.lock().unwrap_or_else(|error| error.into_inner()).configs.len())
}
fn read_words(words: *const c_void) -> [Tokens; 15] {
    let mut lists: [Tokens; 15] = std::array::from_fn(|slot| {
        let count = unsafe { notex_user_word_count(words, slot) };
        (0..count)
            .map(|index| {
                unsafe { CStr::from_ptr(notex_user_word_at(words, slot, index)) }
                    .to_bytes()
                    .to_vec()
            })
            .collect()
    });
    let mut again = true;
    let mut multi = false;
    while again {
        again = false;
        for list in &mut lists {
            for j in 0..list.len().saturating_sub(1) {
                let a = &list[j];
                let b = &list[j + 1];
                let mut same = true;
                let mut z = 0;
                for &ch in a {
                    if matches!(b.get(z), Some(8 | 11)) {
                        multi = true;
                    }
                    if Some(&ch) != b.get(z) {
                        same = false;
                        break;
                    }
                    z += 1;
                }
                if !multi {
                    multi = b.iter().any(|&ch| matches!(ch, 8 | 11));
                }
                if same && multi && b.len() > z {
                    list.swap(j, j + 1);
                    again = true;
                }
            }
        }
    }
    lists
}
fn backward(
    list: &Tokens,
    sc: &Context,
    prefix: bool,
    ignore: bool,
    ends: &[&Groups],
    doc: usize,
    nl: &mut i32,
) -> Option<isize> {
    let offset = -(sc.length_current() as isize);
    let first = sc.relative(offset);
    let lower = if (65..=90).contains(&first) {
        first + 32
    } else {
        first
    };
    let upper = upper(first);
    let initials = if ignore {
        vec![lower, upper]
    } else {
        vec![first]
    };
    for (pass, initial) in initials.iter().enumerate() {
        if pass > 0 && initial == &initials[0] {
            continue;
        }
        for token in list
            .iter()
            .filter(|s| s.first().copied().map(i32::from) == Some(*initial))
        {
            let (mut a_index, mut b_index, mut ws, mut newlines) = (0usize, 0isize, 0u8, 0i32);
            let complete = loop {
                let mut a = token.get(a_index).copied().unwrap_or(0);
                a_index += 1;
                let mut b;
                if matches!(a, 8 | 11) {
                    ws = a;
                    b = sc.relative(offset + b_index);
                    b_index += 1;
                    if white2(b, sc.relative(offset + b_index), &mut newlines, ws) {
                        loop {
                            b = sc.relative(offset + b_index);
                            b_index += 1;
                            if sc.current_pos as isize + offset + b_index > doc as isize
                                || !white2(b, sc.relative(offset + b_index), &mut newlines, ws)
                            {
                                break;
                            }
                        }
                        a = token.get(a_index).copied().unwrap_or(0);
                        a_index += 1;
                    }
                } else {
                    b = sc.relative(offset + b_index);
                    b_index += 1;
                }
                if a == 0 {
                    break true;
                }
                if !equal(a as i32, b, ignore) {
                    break false;
                }
            };
            if !complete {
                continue;
            }
            b_index -= 1;
            let mut delimiter = 0;
            if ws != 0 {
                let next = sc.relative(b_index + offset);
                if white(next) {
                    delimiter = 1;
                }
                if delimiter == 0 && first_match(ends, sc, ignore, b_index + offset) {
                    delimiter = 2;
                }
                if prefix && delimiter == 1 {
                    let saved = b_index;
                    while sc.current_pos as isize + offset + b_index <= doc as isize
                        && white2(
                            sc.relative(offset + b_index),
                            sc.relative(offset + b_index + 1),
                            &mut newlines,
                            ws,
                        )
                    {
                        b_index += 1;
                    }
                    let mut next_word = false;
                    while sc.current_pos as isize + offset + b_index < doc as isize
                        && !white2(
                            sc.relative(offset + b_index),
                            sc.relative(offset + b_index + 1),
                            &mut newlines,
                            ws,
                        )
                    {
                        if first_match(ends, sc, ignore, b_index + offset) {
                            break;
                        }
                        b_index += 1;
                        next_word = true;
                    }
                    if !next_word {
                        b_index = saved;
                    }
                }
            }
            *nl += newlines;
            let movement = b_index + offset;
            if (ws != 0 && delimiter != 0) || (ws == 0 && (movement == 0 || prefix)) {
                return Some(movement);
            }
        }
    }
    None
}
struct Run<'a> {
    source: Source,
    cfg: &'a Config,
    history: &'a mut Vec<Nested>,
    group: Vec<Nested>,
    words: [Tokens; 15],
    prefixes: [bool; 15],
    nest: [i32; 10],
    ignore: bool,
    fold_comments: bool,
    compact: bool,
    pure: i32,
    index: isize,
    nesting: i32,
    visible: bool,
    skip_visible: bool,
    dont_move: bool,
    check_eol: i32,
    nl: i32,
    comment_line: i32,
    previous_comment: i32,
    in_comment: bool,
    in_block: bool,
    continuation: i32,
    line: isize,
    level: i32,
    minimum: i32,
    next: i32,
    previous: i32,
    doc: usize,
}
impl Run<'_> {
    fn backward(&mut self, sc: &mut Context, mask: i32) {
        if sc.length_current() == 0 {
            return;
        }
        let mut folding = 0;
        for n in 0..15 {
            if mask & MASKS[n] != 0
                && let Some(movement) = backward(
                    &self.words[n],
                    sc,
                    self.prefixes[n],
                    self.ignore,
                    &self.cfg.ends(),
                    self.doc,
                    &mut self.nl,
                ) {
                    folding = FOLDS[n];
                    if movement > 0 {
                        sc.forward(movement);
                        self.dont_move = true;
                    }
                    sc.change_state(STYLES[n]);
                    break;
                }
        }
        if folding == 2 {
            self.next -= 1;
            folding = 1;
        }
        if folding == 1 {
            self.minimum = self.minimum.min(self.next);
            self.next += 1;
        } else if folding == 3 {
            self.next -= 1;
        }
    }
    fn push(&mut self, position: usize, state: i32) {
        self.nesting += 1;
        let item = Nested {
            position,
            level: self.nesting,
            index: self.index,
            state,
            close: false,
        };
        self.history.push(item.clone());
        self.group.push(item);
    }
    fn close_group(&mut self) -> i32 {
        self.group.pop();
        if let Some(last) = self.group.last() {
            self.index = last.index;
            last.state
        } else {
            self.index = -1;
            ID
        }
    }
    fn record_close(&mut self, position: usize, state: i32) {
        self.history.push(Nested {
            position,
            level: self.nesting,
            index: self.index,
            state,
            close: true,
        });
        self.nesting -= 1;
    }
    fn nested(&mut self, sc: &Context, region: usize, mask: i32) -> Option<(i32, usize)> {
        for n in 0..11 {
            let (groups, state, key) = if n < 8 {
                (&self.cfg.open[n], DELIM + n as i32, 1 << n)
            } else if n == 8 {
                (&self.cfg.comment_open, COMMENT, 0x100)
            } else if n == 9 {
                (&self.cfg.line_open, LINE, 0x200)
            } else {
                (&self.cfg.operators, OP, 0x1000000)
            };
            if mask & key == 0 {
                continue;
            }
            if n == 9
                && !((self.pure == 0)
                    || (self.pure == 1 && sc.at_line_start)
                    || (self.pure == 2 && !self.visible))
            {
                continue;
            }
            if let Some((index, skip)) = forward(groups, sc, self.ignore) {
                self.index = index as isize;
                return Some((state, skip));
            }
        }
        if mask & 0x4000000 != 0
            && let Some(skip) = number(
                self.cfg,
                &self.cfg.number_ends(region, mask),
                sc,
                self.ignore,
            ) {
                return Some((NUMBER, skip));
            }
        None
    }
    fn nested_transition(&mut self, sc: &mut Context, region: usize, mask: i32, previous: i32) {
        if let Some((state, skip)) = self.nested(sc, region, mask) {
            self.backward(sc, mask);
            if !matches!(state, OP | NUMBER) {
                self.push(sc.current_pos, state);
            }
            sc.set_state(state);
            sc.forward(skip as isize);
            sc.set_state(state);
            if matches!(state, OP | NUMBER) {
                sc.change_state(previous);
            }
            self.dont_move = true;
        }
    }
    fn region(&mut self, sc: &mut Context) {
        let state = sc.state;
        let region = if state >= DELIM {
            (state - DELIM) as usize
        } else if state == COMMENT {
            8
        } else {
            9
        };
        let mask = self.nest[region];
        if region < 8 {
            loop {
                let mut again = false;
                if let Some(tokens) = self.cfg.escape[region].get(self.index.max(0) as usize) {
                    for token in tokens {
                        if matches(sc, token, self.ignore) {
                            let before = sc.current_pos;
                            sc.forward(token.len() as isize + 1);
                            again = sc.current_pos > before;
                        }
                    }
                }
                if !again || !sc.more {
                    break;
                }
            }
        }
        let close = if region < 8 {
            &self.cfg.close[region]
        } else if region == 8 {
            &self.cfg.comment_close
        } else {
            &self.cfg.line_close
        };
        if let Some(tokens) = close.get(self.index.max(0) as usize)
            && let Some(token) = tokens.iter().find(|token| matches(sc, token, self.ignore)) {
                let size = token.len();
                self.record_close(sc.current_pos + size - 1, state);
                self.backward(sc, mask);
                sc.set_state(state);
                let next = if region < 8 {
                    let next = self.close_group();
                    if next != LINE || !matches!(sc.ch, 13 | 10) {
                        sc.forward(size as isize);
                    }
                    if sc.at_line_start {
                        self.check_eol = 2;
                    } else if sc.at_line_end {
                        self.check_eol = 1;
                    }
                    next
                } else {
                    sc.forward(size as isize);
                    if region == 9 && sc.at_line_start {
                        self.visible = false;
                        self.skip_visible = true;
                    }
                    self.close_group()
                };
                sc.set_state(next);
                if region == 8 {
                    self.in_comment = false;
                }
                self.dont_move = true;
                if state != next {
                    return;
                }
            }
        if white(sc.ch) && !white(sc.ch_prev) {
            self.backward(sc, mask);
            sc.set_state(state);
        } else if !white(sc.ch) && white(sc.ch_prev) {
            sc.set_state(state);
        }
        if region == 9 && sc.at_line_end {
            let offset = if sc.ch_prev == 13 { 1 } else { 0 };
            let mut continued = false;
            if let Some(tokens) = self.cfg.line_continue.get(self.index.max(0) as usize) {
                for token in tokens {
                    if token.is_empty() {
                        if !self.dont_move {
                            sc.forward(1);
                        }
                        continue;
                    }
                    continued = token.iter().enumerate().all(|(i, &ch)| {
                        equal(
                            ch as i32,
                            self.source.byte(
                                sc.current_pos as isize - token.len() as isize + i as isize
                                    - offset,
                                0,
                            ) as i32,
                            self.ignore,
                        )
                    });
                    if continued {
                        self.comment_line = 1;
                        break;
                    }
                }
            }
            sc.change_state(LINE);
            if !continued {
                sc.forward(1);
                self.dont_move = true;
                self.check_eol = 2;
                self.record_close(sc.current_pos.wrapping_sub(1), LINE);
                let next = self.close_group();
                sc.set_state(next);
            }
            return;
        }
        self.nested_transition(sc, region, mask, state);
    }
    fn normal(&mut self, sc: &mut Context) {
        if white(sc.ch) {
            self.backward(sc, BWMASK);
            sc.set_state(ID);
            return;
        }
        for n in 0..14 {
            let (groups, state) = match n {
                0 => (&self.cfg.comment_open, COMMENT),
                1 => (&self.cfg.line_open, LINE),
                2..=9 => (&self.cfg.open[n - 2], DELIM + n as i32 - 2),
                10 => (&self.cfg.operators, OP),
                _ => (&self.cfg.folders[n - 11], FOLDER1),
            };
            if n == 1
                && !((self.pure == 0)
                    || (self.pure == 1 && sc.at_line_start)
                    || (self.pure == 2 && !self.visible))
            {
                continue;
            }
            if let Some((index, skip)) = forward(groups, sc, self.ignore) {
                self.index = index as isize;
                if n == 0 && self.fold_comments {
                    self.in_comment = true;
                    if self.comment_line != 2 {
                        self.comment_line = 1;
                    }
                }
                if n == 1 && self.fold_comments && self.comment_line != 2 {
                    self.comment_line = 1;
                }
                self.backward(sc, BWMASK);
                sc.set_state(state);
                if n < 10 {
                    self.push(sc.current_pos, state);
                }
                sc.forward(skip as isize);
                sc.set_state(if n < 10 { state } else { ID });
                self.dont_move = true;
                if sc.at_line_end {
                    self.check_eol = 1;
                }
                if n == 11 {
                    self.minimum = self.minimum.min(self.next);
                    self.next += 1;
                } else if n == 12 {
                    self.next -= 1;
                    self.minimum = self.minimum.min(self.next);
                    self.next += 1;
                } else if n == 13 {
                    self.next -= 1;
                }
                return;
            }
        }
        if self.fold_comments && self.comment_line != 2 {
            self.comment_line = 2;
        }
    }
    fn end_line(&mut self) {
        if self.fold_comments {
            if self.level != self.next {
                self.comment_line = 2;
            }
            if self.continuation > 0 {
                if self.continuation & 4 != 0 {
                    self.in_block = true;
                    self.previous_comment = 1;
                    if self.continuation & 1 == 0 {
                        self.next += 1;
                        self.minimum += 1;
                        self.level += 1;
                        self.previous = (self.minimum | (self.next << 16)) | 0x8000;
                    }
                } else if self.continuation & 2 != 0 {
                    self.previous_comment = 1;
                    if self.continuation & 1 != 0 {
                        self.minimum -= 1;
                        self.next -= 1;
                        self.level -= 1;
                        self.previous = (self.minimum | (self.next << 16)) | 0x8000;
                    }
                }
                self.continuation = 0;
            }
            if self.in_block && self.comment_line != 1 && self.previous_comment == 1 {
                self.next -= 1;
                self.previous = (self.minimum | (self.next << 16)) | 0x8000;
                self.minimum -= 1;
                self.in_block = false;
            }
            if !self.in_block && self.comment_line == 1 && self.previous_comment == 1 {
                self.next += 1;
                self.previous = (self.minimum | (self.next << 16)) | 0x2000 | 0x8000;
                self.minimum = self.next;
                self.in_block = true;
            }
            if self.previous != 0 {
                self.source.set_level(self.line - 1, self.previous);
                self.previous = 0;
            }
        }
        let mut level = self.minimum | (self.next << 16);
        if self.fold_comments && self.comment_line == 1 {
            level |= 0x8000;
        }
        if !self.visible && self.compact {
            level |= 0x1000;
        }
        if self.minimum < self.next {
            level |= 0x2000;
        }
        self.source.set_level(self.line, level);
        for _ in 0..self.nl {
            self.source
                .set_level(self.line, self.next | (self.next << 16));
            self.line += 1;
        }
        self.nl = 0;
        self.line += 1;
        self.level = self.next;
        self.minimum = self.level;
        self.visible = false;
        if self.fold_comments {
            self.previous_comment = if self.comment_line == 1 { 1 } else { 0 };
            self.comment_line = if self.in_comment { 1 } else { 0 };
        }
    }
    fn recolour(&mut self, mut start: usize, _init: i32) -> (usize, i32) {
        let mut init;
        if start > 0 {
            init = self.source.style(start as isize - 1);
            if (4..12).contains(&init) || matches!(init, FOLDER2 | FOLDERC) {
                while start > 0 {
                    start -= 1;
                    if self.source.style(start as isize) != init {
                        break;
                    }
                }
            }
        }
        if start > 0 {
            loop {
                start -= 1;
                if matches!(self.source.byte(start as isize, 0), 13 | 10) || start == 0 {
                    break;
                }
            }
            if start > 0 {
                start += 1;
            }
        }
        if start == 0 {
            self.history.clear();
            self.group.clear();
            return (start, ID);
        }
        self.history.retain(|n| n.position < start);
        let mut from = self.history.len().saturating_sub(1);
        while from > 0 && self.history[from].level > 1 {
            from -= 1;
        }
        for item in &self.history[from..] {
            if !item.close {
                self.group.push(item.clone());
            } else if self.group.last().is_some_and(|last| {
                !last.close
                    && last.level == item.level
                    && last.state == item.state
                    && last.index == item.index
            }) {
                self.group.pop();
            }
        }
        if let Some(last) = self.group.last() {
            init = last.state;
            self.index = last.index;
            self.nesting = last.level;
            for item in &self.group {
                if item.state == COMMENT {
                    self.in_comment = true;
                    self.comment_line = 1;
                }
                if item.state == LINE {
                    self.comment_line = 1;
                }
            }
        } else {
            init = ID;
            self.index = -1;
            self.nesting = 0;
        }
        let line = self.source.line(start as isize);
        if self.source.level(line) & 0x8000 != 0 {
            self.continuation |= 1;
        }
        if line >= 1 && self.source.level(line - 1) & 0x8000 != 0 {
            self.continuation |= 2;
        }
        if line >= 2 && self.source.level(line - 2) & 0x8000 != 0 && self.continuation & 2 != 0 {
            self.continuation |= 4;
        }
        (start, init)
    }
    fn run(&mut self, start: usize, length: usize, init: i32) {
        let (start, init) = if start == 0 {
            self.history.clear();
            (0, ID)
        } else {
            self.recolour(start, init)
        };
        self.line = self.source.line(start as isize);
        self.level = if self.line > 0 {
            self.source.level(self.line - 1) >> 16
        } else {
            0x400
        };
        self.minimum = self.level;
        self.next = self.level;
        let mut sc = Context::new(self.source, start, self.doc - start, init);
        let mut finished = true;
        while finished {
            self.dont_move = false;
            self.check_eol = 0;
            if !sc.more {
                finished = false;
            }
            match sc.state {
                DELIM..=23 | COMMENT | LINE => self.region(&mut sc),
                DEFAULT => self.normal(&mut sc),
                ID
                    if !white(sc.ch) => {
                        if let Some(skip) = number(self.cfg, &self.cfg.ends(), &sc, self.ignore) {
                            sc.set_state(NUMBER);
                            sc.forward(skip as isize);
                            sc.set_state(ID);
                        }
                        if !white(sc.ch) {
                            sc.set_state(DEFAULT);
                            self.skip_visible = true;
                            self.dont_move = true;
                        }
                    }
                _ => {}
            }
            if self.fold_comments
                && !self.in_comment
                && self.comment_line == 0
                && !matches!(sc.state, LINE | ID | DEFAULT)
                && !white(sc.ch)
            {
                self.comment_line = 2;
            }
            if self.skip_visible {
                self.skip_visible = false;
            } else if !self.visible && !white(sc.ch) {
                self.visible = true;
            }
            if (sc.at_line_end && self.check_eol != 1) || (!sc.at_line_end && self.check_eol == 2) {
                self.end_line();
            }
            if !self.dont_move {
                sc.forward(1);
            }
        }
        sc.complete();
        let _ = length;
    }
}
unsafe fn notex_user_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    let buffer = source.property("userDefine.currentBufferID", 0);
    let language = source.property("userDefine.udlName", 0);
    let mut registry = REGISTRY
        .get_or_init(|| Mutex::new(Registry::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if start == 0 || !registry.configs.contains_key(&language) {
        registry
            .configs
            .insert(language, Arc::new(Config::new(source)));
    }
    let cfg = registry.configs[&language].clone();
    let history = registry.nested.entry(buffer).or_default();
    let mut prefixes = [false; 15];
    for n in 0..8 {
        prefixes[n + 7] = source.property(&format!("userDefine.prefixKeywords{}", n + 1), 0) != 0;
    }
    let mut nest = [0; 10];
    for (n, value) in nest.iter_mut().take(8).enumerate() {
        *value = source.property(&format!("userDefine.nesting.{}", n + 16), 0);
    }
    nest[8] = source.property("userDefine.nesting.01", 0) | 0xe00000;
    nest[9] = source.property("userDefine.nesting.02", 0) | 0xe00000;
    Run {
        source,
        cfg: &cfg,
        history,
        group: Vec::new(),
        words: read_words(words),
        prefixes,
        nest,
        ignore: source.property("userDefine.isCaseIgnored", 0) != 0,
        fold_comments: source.property("userDefine.allowFoldOfComments", 0) != 0,
        compact: source.property("userDefine.foldCompact", 0) != 0,
        pure: source.property("userDefine.forcePureLC", 0),
        index: 0,
        nesting: 0,
        visible: false,
        skip_visible: false,
        dont_move: false,
        check_eol: 0,
        nl: 0,
        comment_line: 0,
        previous_comment: 0,
        in_comment: false,
        in_block: false,
        continuation: 0,
        line: 0,
        level: 0x400,
        minimum: 0x400,
        next: 0x400,
        previous: 0,
        doc: start + length,
    }
    .run(start, length, init);
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_user(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_user_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_user(_: usize, _: isize, _: i32, _: crate::lexlib::module::Keywords, _: &mut crate::lexlib::accessor::Accessor) {}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 152, // SCLEX_USER
    name: c"user",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_user, folder: Some(lexilla_fold_user), classes: &[] },
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Secondary keywords and identifiers", c"Documentation comment keywords", c"Fold header keywords"]),
};

#[cfg(test)]
mod registry_tests {
    use super::*;

    #[test]
    fn transient_udl_config_can_be_released_without_clearing_other_languages() {
        let registry = REGISTRY.get_or_init(|| Mutex::new(Registry::default()));
        {
            let mut registry = registry.lock().unwrap();
            registry.configs.insert(-1001, Arc::new(Config::default()));
            registry.configs.insert(-1002, Arc::new(Config::default()));
        }
        forget_language(-1001);
        let mut registry = registry.lock().unwrap();
        assert!(!registry.configs.contains_key(&-1001));
        assert!(registry.configs.remove(&-1002).is_some());
    }
}
