use std::ops::Range;

pub struct Pattern {
    bytes: Vec<u8>,
    prefix: Vec<usize>,
}

impl Pattern {
    pub fn new(bytes: &[u8]) -> Self {
        assert!(!bytes.is_empty());
        let mut prefix = vec![0; bytes.len()];
        let mut matched = 0;
        for index in 1..bytes.len() {
            matched = advance(bytes, &prefix, matched, bytes[index]);
            prefix[index] = matched;
        }
        Self {
            bytes: bytes.to_vec(),
            prefix,
        }
    }

    pub fn find(&self, text: &[u8], start: usize) -> Option<Range<usize>> {
        self.find_where(text, start, |_| true)
    }

    pub(crate) fn find_where(
        &self,
        text: &[u8],
        start: usize,
        mut accept: impl FnMut(&Range<usize>) -> bool,
    ) -> Option<Range<usize>> {
        let tail = text.get(start..)?;
        let mut matched = 0;
        for (index, &byte) in tail.iter().enumerate() {
            matched = advance(&self.bytes, &self.prefix, matched, byte);
            if matched == self.bytes.len() {
                let end = start + index + 1;
                let candidate = end - matched..end;
                if accept(&candidate) {
                    return Some(candidate);
                }
                matched = self.prefix[matched - 1];
            }
        }
        None
    }
}

fn advance(bytes: &[u8], prefix: &[usize], mut matched: usize, byte: u8) -> usize {
    while matched > 0 && bytes[matched] != byte {
        matched = prefix[matched - 1];
    }
    matched + usize::from(bytes[matched] == byte)
}

pub struct Lines {
    number: usize,
    start: usize,
    end: usize,
    next: Option<usize>,
}

impl Lines {
    pub fn new(text: &[u8]) -> Self {
        let (end, next) = bounds(text, 0);
        Self {
            number: 0,
            start: 0,
            end,
            next,
        }
    }

    // Find passes monotonically increasing match positions.
    pub fn at(&mut self, text: &[u8], position: usize) -> (usize, Range<usize>) {
        while let Some(next) = self.next.filter(|&next| next <= position) {
            self.number += 1;
            self.start = next;
            (self.end, self.next) = bounds(text, next);
        }
        (self.number, self.start..self.end)
    }
}

fn bounds(text: &[u8], start: usize) -> (usize, Option<usize>) {
    let Some(offset) = text[start..]
        .iter()
        .position(|&byte| matches!(byte, b'\r' | b'\n'))
    else {
        return (text.len(), None);
    };
    let end = start + offset;
    let crlf = text[end] == b'\r' && text.get(end + 1) == Some(&b'\n');
    (end, Some(end + if crlf { 2 } else { 1 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_prefixes_and_utf8_offsets() {
        let pattern = Pattern::new(b"aabaa");
        assert_eq!(pattern.find("한aaabaa aabaa".as_bytes(), 0), Some(4..9));
        assert_eq!(pattern.find("한aaabaa aabaa".as_bytes(), 9), Some(10..15));
        assert_eq!(pattern.find(b"aaaaaaaaaaaaaaaaa", 0), None);
        assert_eq!(Pattern::new(b"\0").find(b"a\0b", 0), Some(1..2));
    }

    #[test]
    fn tracks_mixed_line_endings_and_final_empty_line() {
        let text = "한\r\nb\rc\n".as_bytes();
        let mut lines = Lines::new(text);
        assert_eq!(lines.at(text, 4), (0, 0..3));
        assert_eq!(lines.at(text, 5), (1, 5..6));
        assert_eq!(lines.at(text, 7), (2, 7..8));
        assert_eq!(lines.at(text, text.len()), (3, 9..9));
    }
}
