// Rust port of Scintilla's RESearch.h/.cxx: the built-in regular expression engine.
// Written by Neil Hodgson <neilh@scintilla.org>, based on the public domain work of
// Ozan S. Yigit, with extensions by Philippe Lhoste and Michael Mullin.
// The original files are in the public domain.
//
// The automaton is the same byte array as the original's `nfa`, so compiled patterns,
// match positions and the quirks of the original (a `?` after a character class acts
// like `*`, a match is never started inside a multi-byte character) are preserved.
// The pattern is read like the original's C string: bytes past the end of the slice
// read as NUL.

use super::char_classify::CharClassify;
use super::Position;

/// Access to the text being searched (`CharacterIndexer`).
pub trait CharacterIndexer {
    fn char_at(&self, index: Position) -> u8;
    fn move_position_outside_char(&self, pos: Position, move_dir: Position) -> Position;
}

pub const MAXTAG: usize = 10;
pub const NOTFOUND: Position = -1;

const MAXNFA: usize = 4096;
const MAXCHR: i32 = 256;
const BITBLK: usize = MAXCHR as usize / 8;
const BITIND: u8 = 0o7;

const OKP: i32 = 1;
const NOP: i32 = 0;

const END: u8 = 0;
const CHR: u8 = 1;
const ANY: u8 = 2;
const CCL: u8 = 3;
const BOL: u8 = 4;
const EOL: u8 = 5;
const BOT: u8 = 6;
const EOT: u8 = 7;
const BOW: u8 = 8;
const EOW: u8 = 9;
const REF: u8 = 10;
const CLO: u8 = 11;
/// 0 to 1 closure.
const CLQ: u8 = 12;
/// Lazy closure.
const LCLO: u8 = 13;

/// Skip values past a closure: `[CLO] ANY END`, `[CLO] CHR chr END`, `[CLO] CCL 32 bytes END`.
const ANYSKIP: usize = 2;
const CHRSKIP: usize = 3;
const CCLSKIP: usize = 34;

pub type MatchPositions = [Position; MAXTAG];

#[derive(Clone)]
pub struct RESearch {
    pub bopat: MatchPositions,
    pub eopat: MatchPositions,
    line_start_pos: Position,
    line_end_pos: Position,
    nfa: Box<[u8; MAXNFA]>,
    sta: i32,
    failure: i32,
    bittab: [u8; BITBLK],
}

impl Default for RESearch {
    fn default() -> Self {
        Self::new()
    }
}

const fn escape_value(ch: u8) -> u8 {
    match ch {
        b'a' => 0x07,
        b'b' => 0x08,
        b'f' => 0x0C,
        b'n' => b'\n',
        b'r' => b'\r',
        b't' => b'\t',
        b'v' => 0x0B,
        _ => 0,
    }
}

const fn hex_digit(hd: u8) -> i32 {
    match hd {
        b'0'..=b'9' => (hd - b'0') as i32,
        b'A'..=b'F' => (hd - b'A' + 10) as i32,
        b'a'..=b'f' => (hd - b'a' + 10) as i32,
        _ => -1,
    }
}

const fn get_hexa_char(hd1: u8, hd2: u8) -> i32 {
    let high = hex_digit(hd1);
    if high < 0 {
        return -1;
    }
    let low = hex_digit(hd2);
    if low < 0 {
        return -1;
    }
    16 * high + low
}

fn is_in_set(set: &[u8], c: u8) -> bool {
    set[usize::from(c >> 3)] & (1 << (c & BITIND)) != 0
}

/// The pattern as the original reads it: a C string, NUL past the end.
struct Pattern<'a>(&'a [u8]);

impl Pattern<'_> {
    fn at(&self, index: usize) -> u8 {
        self.0.get(index).copied().unwrap_or(0)
    }
}

impl RESearch {
    pub fn new() -> Self {
        let mut search = Self {
            bopat: [NOTFOUND; MAXTAG],
            eopat: [NOTFOUND; MAXTAG],
            line_start_pos: 0,
            line_end_pos: 0,
            nfa: Box::new([0; MAXNFA]),
            sta: NOP,
            failure: 0,
            bittab: [0; BITBLK],
        };
        search.nfa[0] = END;
        search.clear();
        search
    }

    pub fn clear(&mut self) {
        self.bopat.fill(NOTFOUND);
        self.eopat.fill(NOTFOUND);
    }

    pub fn set_line_range(&mut self, start_pos: Position, end_pos: Position) {
        self.line_start_pos = start_pos;
        self.line_end_pos = end_pos;
    }

    fn ch_set(&mut self, c: u8) {
        self.bittab[usize::from(c >> 3)] |= 1 << (c & BITIND);
    }

    fn ch_set_with_case(&mut self, c: u8, case_sensitive: bool) {
        self.ch_set(c);
        if !case_sensitive {
            if c.is_ascii_lowercase() {
                self.ch_set(c - b'a' + b'A');
            } else if c.is_ascii_uppercase() {
                self.ch_set(c - b'A' + b'a');
            }
        }
    }

    /// Called when the parser finds a backslash not followed by a valid expression.
    /// `pattern_index` is the byte after the backslash. Returns the character or -1
    /// for a character class (added to `bittab`) and the extra bytes consumed.
    fn get_backslash_expression(&mut self, pattern: &Pattern, pattern_index: usize, incr: &mut usize, char_class: &CharClassify) -> i32 {
        *incr = 0;
        let mut result = -1;
        let bsc = pattern.at(pattern_index);
        if bsc == 0 {
            // \ at end of pattern, take it literally
            return i32::from(b'\\');
        }
        match bsc {
            b'a' | b'b' | b'n' | b'f' | b'r' | b't' | b'v' => result = i32::from(escape_value(bsc)),
            b'x' => {
                let hex_value = get_hexa_char(pattern.at(pattern_index + 1), pattern.at(pattern_index + 2));
                if hex_value >= 0 {
                    result = hex_value;
                    *incr = 2;
                } else {
                    result = i32::from(b'x');
                }
            }
            b'd' => {
                for c in b'0'..=b'9' {
                    self.ch_set(c);
                }
            }
            b'D' => {
                for c in 0..=255u8 {
                    if !c.is_ascii_digit() {
                        self.ch_set(c);
                    }
                }
            }
            b's' => {
                for c in [b' ', b'\t', b'\n', b'\r', 0x0C, 0x0B] {
                    self.ch_set(c);
                }
            }
            b'S' => {
                for c in 0..=255u8 {
                    if c != b' ' && !(0x09..=0x0D).contains(&c) {
                        self.ch_set(c);
                    }
                }
            }
            b'w' => {
                for c in 0..=255u8 {
                    if char_class.is_word(c) {
                        self.ch_set(c);
                    }
                }
            }
            b'W' => {
                for c in 0..=255u8 {
                    if !char_class.is_word(c) {
                        self.ch_set(c);
                    }
                }
            }
            _ => result = i32::from(bsc),
        }
        result
    }

    fn badpat(&mut self, message: &'static str) -> Option<&'static str> {
        self.nfa[0] = END;
        Some(message)
    }

    fn emit_class(&mut self, mp: &mut usize, mask: u8) {
        self.nfa[*mp] = CCL;
        *mp += 1;
        for index in 0..BITBLK {
            self.nfa[*mp] = mask ^ self.bittab[index];
            *mp += 1;
        }
        self.bittab.fill(0);
    }

    /// Compiles `pattern` (the first `length` bytes, read as a C string) into the
    /// automaton. Returns an error message on failure.
    pub fn compile(&mut self, pattern_bytes: &[u8], length: Position, case_sensitive: bool, posix: bool, char_class: &CharClassify) -> Option<&'static str> {
        let pattern = Pattern(pattern_bytes);
        if length == 0 {
            if self.sta != 0 {
                return None;
            }
            return self.badpat("No previous regular expression");
        }

        self.bittab.fill(0);
        self.nfa[0] = END;

        let mut mp = 0usize; // nfa pointer
        let mut sp = 0usize; // another saved pointer
        let mp_max = MAXNFA - BITBLK - 10;

        let mut tagstk = [0i32; MAXTAG]; // subpat tag stack
        let mut tagi = 0usize; // tag stack index
        let mut tagc = 1i32; // actual tag count

        self.sta = NOP;

        let mut p = 0usize; // pattern pointer
        let mut i: Position = 0;
        while i < length {
            if mp > mp_max {
                return self.badpat("Pattern too long");
            }
            let mut lp = mp; // saved pointer
            match pattern.at(p) {
                b'.' => {
                    self.nfa[mp] = ANY;
                    mp += 1;
                }
                b'^' => {
                    if p == 0 {
                        self.nfa[mp] = BOL;
                        mp += 1;
                    } else {
                        self.nfa[mp] = CHR;
                        self.nfa[mp + 1] = pattern.at(p);
                        mp += 2;
                    }
                }
                b'$' => {
                    if pattern.at(p + 1) == 0 {
                        self.nfa[mp] = EOL;
                        mp += 1;
                    } else {
                        self.nfa[mp] = CHR;
                        self.nfa[mp + 1] = pattern.at(p);
                        mp += 2;
                    }
                }
                b'[' => {
                    let mut prev_char: i32 = 0;
                    let mut mask: u8 = 0; // xor mask -CCL/NCL

                    i += 1;
                    p += 1;
                    if pattern.at(p) == b'^' {
                        mask = 0xFF;
                        i += 1;
                        p += 1;
                    }
                    if pattern.at(p) == b'-' {
                        // real dash
                        i += 1;
                        prev_char = i32::from(pattern.at(p));
                        self.ch_set(pattern.at(p));
                        p += 1;
                    }
                    if pattern.at(p) == b']' {
                        // real brace
                        i += 1;
                        prev_char = i32::from(pattern.at(p));
                        self.ch_set(pattern.at(p));
                        p += 1;
                    }
                    while pattern.at(p) != 0 && pattern.at(p) != b']' {
                        if pattern.at(p) == b'-' {
                            if prev_char < 0 {
                                // Previous def. was a char class like \d, take dash literally
                                prev_char = i32::from(pattern.at(p));
                                self.ch_set(pattern.at(p));
                            } else if pattern.at(p + 1) != 0 {
                                if pattern.at(p + 1) != b']' {
                                    let mut c1 = prev_char + 1;
                                    i += 1;
                                    p += 1;
                                    let mut c2 = i32::from(pattern.at(p));
                                    if c2 == i32::from(b'\\') {
                                        if pattern.at(p + 1) == 0 {
                                            // End of RE
                                            return self.badpat("Missing ]");
                                        }
                                        i += 1;
                                        p += 1;
                                        let mut incr = 0;
                                        c2 = self.get_backslash_expression(&pattern, p, &mut incr, char_class);
                                        i += incr as Position;
                                        p += incr;
                                        if c2 >= 0 {
                                            // Convention: \c (c is any char) is case sensitive, whatever the option
                                            self.ch_set(c2 as u8);
                                            prev_char = c2;
                                        } else {
                                            // bittab is already changed
                                            prev_char = -1;
                                        }
                                    }
                                    if prev_char < 0 {
                                        // Char after dash is char class like \d, take dash literally
                                        prev_char = i32::from(b'-');
                                        self.ch_set(b'-');
                                    } else {
                                        // Put all chars between c1 and c2 included in the char set
                                        while c1 <= c2 {
                                            self.ch_set_with_case(c1 as u8, case_sensitive);
                                            c1 += 1;
                                        }
                                    }
                                } else {
                                    // Dash before the ], take it literally
                                    prev_char = i32::from(pattern.at(p));
                                    self.ch_set(pattern.at(p));
                                }
                            } else {
                                return self.badpat("Missing ]");
                            }
                        } else if pattern.at(p) == b'\\' && pattern.at(p + 1) != 0 {
                            i += 1;
                            p += 1;
                            let mut incr = 0;
                            let c = self.get_backslash_expression(&pattern, p, &mut incr, char_class);
                            i += incr as Position;
                            p += incr;
                            if c >= 0 {
                                // Convention: \c (c is any char) is case sensitive, whatever the option
                                self.ch_set(c as u8);
                                prev_char = c;
                            } else {
                                // bittab is already changed
                                prev_char = -1;
                            }
                        } else {
                            prev_char = i32::from(pattern.at(p));
                            self.ch_set_with_case(pattern.at(p), case_sensitive);
                        }
                        i += 1;
                        p += 1;
                    }
                    if pattern.at(p) == 0 {
                        return self.badpat("Missing ]");
                    }
                    self.emit_class(&mut mp, mask);
                }
                op @ (b'*' | b'+' | b'?') => {
                    if p == 0 {
                        return self.badpat("Empty closure");
                    }
                    lp = sp; // previous opcode
                    if self.nfa[lp] == CLO || self.nfa[lp] == LCLO {
                        // equivalence...
                    } else {
                        if matches!(self.nfa[lp], BOL | BOT | EOT | BOW | EOW | REF) {
                            return self.badpat("Illegal closure");
                        }
                        if op == b'+' {
                            sp = mp;
                            while lp < sp {
                                self.nfa[mp] = self.nfa[lp];
                                mp += 1;
                                lp += 1;
                            }
                        }
                        self.nfa[mp] = END;
                        self.nfa[mp + 1] = END;
                        mp += 2;
                        sp = mp;

                        mp -= 1;
                        while mp > lp {
                            self.nfa[mp] = self.nfa[mp - 1];
                            mp -= 1;
                        }
                        self.nfa[mp] = if op == b'?' {
                            CLQ
                        } else if pattern.at(p + 1) == b'?' {
                            LCLO
                        } else {
                            CLO
                        };
                        mp = sp;
                    }
                }
                b'\\' => {
                    // tags, backrefs...
                    i += 1;
                    p += 1;
                    match pattern.at(p) {
                        b'<' => {
                            self.nfa[mp] = BOW;
                            mp += 1;
                        }
                        b'>' => {
                            if self.nfa[sp] == BOW {
                                return self.badpat("Null pattern inside \\<\\>");
                            }
                            self.nfa[mp] = EOW;
                            mp += 1;
                        }
                        digit @ b'1'..=b'9' => {
                            let n = i32::from(digit - b'0');
                            if tagi > 0 && tagstk[tagi] == n {
                                return self.badpat("Cyclical reference");
                            }
                            if tagc > n {
                                self.nfa[mp] = REF;
                                self.nfa[mp + 1] = n as u8;
                                mp += 2;
                            } else {
                                return self.badpat("Undetermined reference");
                            }
                        }
                        b'(' if !posix => {
                            if tagc < MAXTAG as i32 {
                                tagi += 1;
                                tagstk[tagi] = tagc;
                                self.nfa[mp] = BOT;
                                self.nfa[mp + 1] = tagc as u8;
                                mp += 2;
                                tagc += 1;
                            } else {
                                return self.badpat("Too many \\(\\) pairs");
                            }
                        }
                        b')' if !posix => {
                            if self.nfa[sp] == BOT {
                                return self.badpat("Null pattern inside \\(\\)");
                            }
                            if tagi > 0 {
                                self.nfa[mp] = EOT;
                                self.nfa[mp + 1] = tagstk[tagi] as u8;
                                mp += 2;
                                tagi -= 1;
                            } else {
                                return self.badpat("Unmatched \\)");
                            }
                        }
                        _ => {
                            let mut incr = 0;
                            let c = self.get_backslash_expression(&pattern, p, &mut incr, char_class);
                            i += incr as Position;
                            p += incr;
                            if c >= 0 {
                                self.nfa[mp] = CHR;
                                self.nfa[mp + 1] = c as u8;
                                mp += 2;
                            } else {
                                self.emit_class(&mut mp, 0);
                            }
                        }
                    }
                }
                ch => {
                    // an ordinary char
                    if posix && ch == b'(' {
                        if tagc < MAXTAG as i32 {
                            tagi += 1;
                            tagstk[tagi] = tagc;
                            self.nfa[mp] = BOT;
                            self.nfa[mp + 1] = tagc as u8;
                            mp += 2;
                            tagc += 1;
                        } else {
                            return self.badpat("Too many () pairs");
                        }
                    } else if posix && ch == b')' {
                        if self.nfa[sp] == BOT {
                            return self.badpat("Null pattern inside ()");
                        }
                        if tagi > 0 {
                            self.nfa[mp] = EOT;
                            self.nfa[mp + 1] = tagstk[tagi] as u8;
                            mp += 2;
                            tagi -= 1;
                        } else {
                            return self.badpat("Unmatched )");
                        }
                    } else {
                        // NUL inside the pattern: taken as raw backslash
                        let c = if ch == 0 { b'\\' } else { ch };
                        if case_sensitive || !char_class.is_word(c) {
                            self.nfa[mp] = CHR;
                            self.nfa[mp + 1] = c;
                            mp += 2;
                        } else {
                            self.ch_set_with_case(c, false);
                            self.emit_class(&mut mp, 0);
                        }
                    }
                }
            }
            sp = lp;
            i += 1;
            p += 1;
        }
        if tagi > 0 {
            return self.badpat(if posix { "Unmatched (" } else { "Unmatched \\(" });
        }
        self.nfa[mp] = END;
        self.sta = OKP;
        None
    }

    /// Executes the automaton to find a match in `lp..endp`. On success `bopat[0]`
    /// and `eopat[0]` hold the matched range and 1 is returned.
    pub fn execute(&mut self, ci: &dyn CharacterIndexer, mut lp: Position, endp: Position, char_class: &CharClassify) -> i32 {
        let mut ep = NOTFOUND;
        self.failure = 0;
        self.clear();
        let Self { bopat, eopat, line_start_pos, line_end_pos, nfa, failure, .. } = self;
        let ap: &[u8] = &nfa[..];
        let line_end_pos = *line_end_pos;
        let mut matcher = Matcher { ci, char_class, bopat, eopat, failure, line_start_pos: *line_start_pos, line_end_pos };

        match ap[0] {
            BOL => {
                // anchored: match from BOL only
                ep = matcher.p_match(lp, endp, ap);
            }
            EOL => {
                // just searching for end of line normal path doesn't work
                if endp == line_end_pos && ap[1] == END {
                    lp = endp;
                    ep = lp;
                } else {
                    return 0;
                }
            }
            END => {
                // munged automaton. fail always
                return 0;
            }
            first => {
                if first == CHR {
                    // ordinary char: locate it fast
                    let c = ap[1];
                    while lp < endp && ci.char_at(lp) != c {
                        lp += 1;
                    }
                    if lp >= endp {
                        // if EOS, fail, else fall through.
                        return 0;
                    }
                }
                // regular matching all the way.
                while lp < endp {
                    ep = matcher.p_match(lp, endp, ap);
                    if ep != NOTFOUND {
                        // fix match started from middle of character like DBCS trailing ASCII byte
                        let pos = ci.move_position_outside_char(lp, -1);
                        if pos != lp {
                            ep = NOTFOUND;
                        } else {
                            break;
                        }
                    }
                    lp += 1;
                }
            }
        }
        if ep == NOTFOUND {
            // similar to EOL, match EOW at line end
            if endp == line_end_pos && ap[0] == EOW {
                if (ap[1] == END || (ap[1] == EOL && ap[2] == END)) && char_class.is_word(ci.char_at(lp - 1)) {
                    lp = endp;
                    ep = lp;
                } else {
                    return 0;
                }
            } else {
                return 0;
            }
        }

        ep = ci.move_position_outside_char(ep, 1);
        self.bopat[0] = lp;
        self.eopat[0] = ep;
        1
    }
}

/// The state `PMatch` reads and writes while the automaton is borrowed.
struct Matcher<'a> {
    ci: &'a dyn CharacterIndexer,
    char_class: &'a CharClassify,
    bopat: &'a mut MatchPositions,
    eopat: &'a mut MatchPositions,
    failure: &'a mut i32,
    line_start_pos: Position,
    line_end_pos: Position,
}

impl Matcher<'_> {
    fn is_word(&self, ch: u8) -> bool {
        self.char_class.is_word(ch)
    }

    /// `PMatch`: matches the automaton `nfa` at `lp`.
    fn p_match(&mut self, mut lp: Position, endp: Position, nfa: &[u8]) -> Position {
        let ci = self.ci;
        let mut ap = 0usize;
        loop {
            let op = nfa[ap];
            ap += 1;
            if op == END {
                break;
            }
            match op {
                CHR => {
                    let matched = ci.char_at(lp) == nfa[ap];
                    lp += 1;
                    ap += 1;
                    if !matched {
                        return NOTFOUND;
                    }
                }
                ANY => {
                    let at_end = lp >= endp;
                    lp += 1;
                    if at_end {
                        return NOTFOUND;
                    }
                }
                CCL => {
                    if lp >= endp {
                        return NOTFOUND;
                    }
                    let ch = ci.char_at(lp);
                    lp += 1;
                    if !is_in_set(&nfa[ap..], ch) {
                        return NOTFOUND;
                    }
                    ap += BITBLK;
                }
                BOL => {
                    if lp != self.line_start_pos {
                        return NOTFOUND;
                    }
                }
                EOL => {
                    if lp < self.line_end_pos {
                        return NOTFOUND;
                    }
                }
                BOT => {
                    if lp != ci.move_position_outside_char(lp, -1) {
                        return NOTFOUND;
                    }
                    self.bopat[usize::from(nfa[ap])] = lp;
                    ap += 1;
                }
                EOT => {
                    lp = ci.move_position_outside_char(lp, 1);
                    self.eopat[usize::from(nfa[ap])] = lp;
                    ap += 1;
                }
                BOW => {
                    if (lp != self.line_start_pos && self.is_word(ci.char_at(lp - 1))) || !self.is_word(ci.char_at(lp)) {
                        return NOTFOUND;
                    }
                }
                EOW => {
                    if lp == self.line_start_pos || !self.is_word(ci.char_at(lp - 1)) || self.is_word(ci.char_at(lp)) {
                        return NOTFOUND;
                    }
                }
                REF => {
                    let n = usize::from(nfa[ap]);
                    ap += 1;
                    let mut bp = self.bopat[n]; // beginning of subpat...
                    let ep = self.eopat[n]; // ending of subpat...
                    while bp < ep {
                        let matched = ci.char_at(bp) == ci.char_at(lp);
                        bp += 1;
                        lp += 1;
                        if !matched {
                            return NOTFOUND;
                        }
                    }
                }
                LCLO | CLQ | CLO => {
                    let are = lp; // to save the line ptr.
                    let n = match nfa[ap] {
                        ANY => {
                            if op == CLO || op == LCLO {
                                lp = lp.max(endp);
                            } else if lp < endp {
                                lp += 1;
                            }
                            ANYSKIP
                        }
                        CHR => {
                            let c = nfa[ap + 1];
                            if op == CLO || op == LCLO {
                                while lp < endp && c == ci.char_at(lp) {
                                    lp += 1;
                                }
                            } else if lp < endp && c == ci.char_at(lp) {
                                lp += 1;
                            }
                            CHRSKIP
                        }
                        CCL => {
                            while lp < endp && is_in_set(&nfa[ap + 1..], ci.char_at(lp)) {
                                lp += 1;
                            }
                            CCLSKIP
                        }
                        _ => {
                            *self.failure = 1;
                            return NOTFOUND;
                        }
                    };
                    ap += n;

                    let mut llp = lp; // lazy lp for LCLO
                    let mut e = NOTFOUND; // extra pointer for CLO
                    let rest = &nfa[ap..];
                    while llp >= are {
                        let q = self.p_match(llp, endp, rest);
                        if q != NOTFOUND {
                            e = q;
                            lp = llp;
                            if op != LCLO {
                                return e;
                            }
                        }
                        if rest[0] == END {
                            return e;
                        }
                        llp -= 1;
                    }
                    if rest[0] == EOT {
                        self.p_match(lp, endp, rest);
                    }
                    return e;
                }
                _ => return NOTFOUND,
            }
        }
        lp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Text<'a>(&'a [u8]);

    impl CharacterIndexer for Text<'_> {
        fn char_at(&self, index: Position) -> u8 {
            usize::try_from(index).ok().and_then(|index| self.0.get(index)).copied().unwrap_or(0)
        }
        fn move_position_outside_char(&self, pos: Position, _move_dir: Position) -> Position {
            pos
        }
    }

    fn find(pattern: &str, text: &str, case_sensitive: bool, posix: bool) -> Option<(Position, Position, MatchPositions, MatchPositions)> {
        let classify = CharClassify::new();
        let mut search = RESearch::new();
        assert_eq!(search.compile(pattern.as_bytes(), pattern.len() as Position, case_sensitive, posix, &classify), None, "{pattern}");
        let end = text.len() as Position;
        search.set_line_range(0, end);
        (search.execute(&Text(text.as_bytes()), 0, end, &classify) != 0).then(|| (search.bopat[0], search.eopat[0], search.bopat, search.eopat))
    }

    #[test]
    fn matches_like_the_original_engine() {
        assert_eq!(find("b+", "abbbc", true, false).map(|m| (m.0, m.1)), Some((1, 4)));
        assert_eq!(find("b*?c", "abbbc", true, false).map(|m| (m.0, m.1)), Some((1, 5)));
        assert_eq!(find("^ab", "xab", true, false), None);
        assert_eq!(find("c$", "abc", true, false).map(|m| (m.0, m.1)), Some((2, 3)));
        assert_eq!(find("[A-C]+", "xxabcd", false, false).map(|m| (m.0, m.1)), Some((2, 5)));
        assert_eq!(find("\\<wor", "a word", true, false).map(|m| (m.0, m.1)), Some((2, 5)));
        let tagged = find("\\(fo.*\\)-\\1", "x foo-foo", true, false).unwrap();
        assert_eq!((tagged.0, tagged.1, tagged.2[1], tagged.3[1]), (2, 9, 2, 5));
        let posix = find("(a)(b)", "zab", true, true).unwrap();
        assert_eq!((posix.2[2], posix.3[2]), (2, 3));
        assert_eq!(find("\\x41", "zA", true, false).map(|m| m.0), Some(1));
    }

    #[test]
    fn reports_compile_errors() {
        let classify = CharClassify::new();
        let mut search = RESearch::new();
        for pattern in ["*a", "[ab", "\\(a", "a\\)", "\\1", "^*", "\\<\\>"] {
            assert!(search.compile(pattern.as_bytes(), pattern.len() as Position, true, false, &classify).is_some(), "{pattern}");
        }
        assert_eq!(search.compile(b"", 0, true, false, &classify), Some("No previous regular expression"));
        assert_eq!(search.compile(b"a", 1, true, false, &classify), None);
        assert_eq!(search.compile(b"", 0, true, false, &classify), None);
    }
}
