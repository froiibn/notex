//! Lexilla's `WordList` (lexlib/WordList.h, WordList.cxx).
//! Based on Lexilla by Neil Hodgson. See lexilla/License.txt.
use super::accessor::make_lower_case;

/// The keyword list a lexer receives through `WordListSet`.
pub struct WordList {
    /// The list text with separators replaced by NUL and a final NUL.
    list: Vec<u8>,
    /// Sorted word offsets into `list`, then the offset of the final NUL.
    words: Option<Vec<usize>>,
    len: usize,
    only_line_ends: bool,
    starts: [i32; 256],
}

impl Default for WordList {
    fn default() -> Self {
        Self::new(false)
    }
}

fn c_str(text: &[u8]) -> &[u8] {
    text.iter()
        .position(|&byte| byte == 0)
        .map_or(text, |end| &text[..end])
}

#[inline]
fn at(text: &[u8], index: usize) -> u8 {
    text.get(index).copied().unwrap_or(0)
}

impl WordList {
    pub fn new(only_line_ends: bool) -> Self {
        let mut starts = [0; 256];
        starts[0] = -1;
        Self {
            list: Vec::new(),
            words: None,
            len: 0,
            only_line_ends,
            starts,
        }
    }

    /// Word `n` without its terminator; the entry at `len` is empty.
    fn word(&self, n: usize) -> &[u8] {
        let words = self.words.as_ref().expect("word list");
        c_str(&self.list[words[n]..])
    }
    /// Byte `k` of word `n`, reading its terminator as 0.
    #[inline]
    fn byte(&self, n: usize, k: usize) -> u8 {
        let words = self.words.as_ref().expect("word list");
        at(&self.list, words[n] + k)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn length(&self) -> i32 {
        self.len as i32
    }
    pub fn word_at(&self, n: usize) -> &[u8] {
        self.word(n)
    }
    pub fn clear(&mut self) {
        self.list.clear();
        self.words = None;
        self.len = 0;
    }

    fn split(list: &mut [u8], only_line_ends: bool) -> Vec<usize> {
        let separator = |byte: u8| {
            matches!(byte, b'\r' | b'\n') || (!only_line_ends && matches!(byte, b' ' | b'\t'))
        };
        let length = list.len() - 1;
        let mut words = Vec::new();
        let mut previous = 0u8;
        for (index, byte) in list[..length].iter_mut().enumerate() {
            if !separator(*byte) {
                if previous == 0 {
                    words.push(index);
                }
            } else {
                *byte = 0;
            }
            previous = *byte;
        }
        words
    }

    /// `Set`: returns whether the list changed.
    pub fn set(&mut self, text: &[u8], lower_case: bool) -> bool {
        let text = c_str(text);
        let mut list = Vec::with_capacity(text.len() + 1);
        list.extend_from_slice(text);
        list.push(0);
        if lower_case {
            for byte in &mut list {
                *byte = make_lower_case(*byte);
            }
        }
        let mut words = Self::split(&mut list, self.only_line_ends);
        words.sort_unstable_by(|&a, &b| c_str(&list[a..]).cmp(c_str(&list[b..])));
        let count = words.len();
        if count == self.len {
            let unchanged = (0..count).all(|index| c_str(&list[words[index]..]) == self.word(index));
            if unchanged {
                return false;
            }
        }
        words.push(list.len() - 1);
        self.list = list;
        self.words = Some(words);
        self.len = count;
        self.starts = [-1; 256];
        for index in (0..count).rev() {
            let first = self.byte(index, 0);
            self.starts[usize::from(first)] = index as i32;
        }
        true
    }

    fn prefix_match(&self, s: &[u8]) -> bool {
        let start = self.starts[usize::from(b'^')];
        if start < 0 {
            return false;
        }
        let mut j = start as usize;
        while self.byte(j, 0) == b'^' {
            if s.starts_with(&self.word(j)[1..]) {
                return true;
            }
            j += 1;
        }
        false
    }

    /// `InList(const char *)`: `s` is read up to its first NUL.
    pub fn in_list_cstr(&self, s: &[u8]) -> bool {
        if self.words.is_none() {
            return false;
        }
        let s = c_str(s);
        let first = at(s, 0);
        let start = self.starts[usize::from(first)];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == first {
                if at(s, 1) == self.byte(j, 1) && &self.word(j)[1..] == s.get(1..).unwrap_or(&[]) {
                    return true;
                }
                j += 1;
            }
        }
        self.prefix_match(s)
    }

    /// `InList(std::string_view)`: embedded NUL bytes are part of the value.
    pub fn in_list(&self, s: &[u8]) -> bool {
        if self.words.is_none() || s.is_empty() {
            return false;
        }
        let first = s[0];
        let start = self.starts[usize::from(first)];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == first {
                if self.word(j)[1..] == s[1..] {
                    return true;
                }
                j += 1;
            }
        }
        let start = self.starts[usize::from(b'^')];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == b'^' {
                if s.starts_with(&self.word(j)[1..]) {
                    return true;
                }
                j += 1;
            }
        }
        false
    }

    /// `InListAbbreviated`.
    pub fn in_list_abbreviated(&self, s: &[u8], marker: u8) -> bool {
        if self.words.is_none() {
            return false;
        }
        let s = c_str(s);
        let first = at(s, 0);
        let start = self.starts[usize::from(first)];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == first {
                let mut subword = false;
                let mut a = 1;
                if self.byte(j, 1) == marker {
                    subword = true;
                    a += 1;
                }
                if at(s, 1) == self.byte(j, a) {
                    let mut b = 1;
                    while self.byte(j, a) != 0 && self.byte(j, a) == at(s, b) {
                        a += 1;
                        if self.byte(j, a) == marker {
                            subword = true;
                            a += 1;
                        }
                        b += 1;
                    }
                    if (self.byte(j, a) == 0 || subword) && at(s, b) == 0 {
                        return true;
                    }
                }
                j += 1;
            }
        }
        self.prefix_match(s)
    }

    /// `InListAbridged`.
    pub fn in_list_abridged(&self, s: &[u8], marker: u8) -> bool {
        if self.words.is_none() {
            return false;
        }
        let s = c_str(s);
        let first = at(s, 0);
        let start = self.starts[usize::from(first)];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == first {
                let (mut a, mut b) = (0usize, 0usize);
                while self.byte(j, a) != 0 && self.byte(j, a) == at(s, b) {
                    a += 1;
                    if self.byte(j, a) == marker {
                        a += 1;
                        let suffix_a = self.word(j).len().saturating_sub(a);
                        let suffix_b = s.len().saturating_sub(b);
                        if suffix_a >= suffix_b {
                            break;
                        }
                        b += suffix_b - suffix_a - 1;
                    }
                    b += 1;
                }
                if self.byte(j, a) == 0 && at(s, b) == 0 {
                    return true;
                }
                j += 1;
            }
        }
        let start = self.starts[usize::from(marker)];
        if start >= 0 {
            let mut j = start as usize;
            while self.byte(j, 0) == marker {
                let suffix = &self.word(j)[1..];
                if suffix.len() <= s.len() && &s[s.len() - suffix.len()..] == suffix {
                    return true;
                }
                j += 1;
            }
        }
        false
    }
}

impl PartialEq for WordList {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && (0..self.len).all(|index| self.word(index) == other.word(index))
    }
}
