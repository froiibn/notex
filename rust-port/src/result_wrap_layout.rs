use std::ops::Range;

pub(super) struct Lines {
    pub(super) ranges: Vec<Range<usize>>,
    pub(super) clipped: bool,
}

pub(super) fn wrap(
    text: &[u16],
    maximum: usize,
    mut fitting: impl FnMut(&[u16]) -> usize,
) -> Lines {
    let mut ranges = Vec::with_capacity(maximum.min(32));
    let mut start = 0;
    while start < text.len() && ranges.len() < maximum {
        let remainder = &text[start..];
        let fit = boundary(remainder, fitting(remainder));
        let end = if fit < remainder.len() {
            word_break(&remainder[..fit]).unwrap_or(fit)
        } else {
            fit
        };
        ranges.push(start..start + end);
        start += end;
    }
    Lines {
        ranges,
        clipped: start < text.len(),
    }
}

pub(super) fn boundary(text: &[u16], limit: usize) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut end = limit.clamp(1, text.len());
    if end < text.len()
        && (0xd800..=0xdbff).contains(&text[end - 1])
        && (0xdc00..=0xdfff).contains(&text[end])
    {
        if end == 1 {
            end += 1;
        } else {
            end -= 1;
        }
    }
    end
}

fn word_break(text: &[u16]) -> Option<usize> {
    let space = |unit: u16| matches!(unit, 0x09 | 0x20 | 0x1680 | 0x2000..=0x2006 | 0x2008..=0x200a | 0x205f | 0x3000);
    let boundary = text.iter().rposition(|&unit| space(unit))? + 1;
    text[..boundary]
        .iter()
        .any(|&unit| !space(unit))
        .then_some(boundary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: usize, maximum: usize) -> (Vec<String>, bool) {
        let text: Vec<_> = text.encode_utf16().collect();
        let result = wrap(&text, maximum, |line| width.min(line.len()));
        (
            result
                .ranges
                .into_iter()
                .map(|range| String::from_utf16(&text[range]).unwrap())
                .collect(),
            result.clipped,
        )
    }

    #[test]
    fn wraps_at_words_and_preserves_source_units() {
        assert_eq!(
            lines("one two three", 5, 8),
            (vec!["one ".into(), "two ".into(), "three".into()], false)
        );
        assert_eq!(
            lines("  verylongword", 5, 8),
            (vec!["  ver".into(), "ylong".into(), "word".into()], false)
        );
        assert_eq!(lines("", 5, 8), (Vec::new(), false));
    }

    #[test]
    fn breaks_long_words_without_splitting_surrogates() {
        assert_eq!(
            lines("a😀b", 2, 8),
            (vec!["a".into(), "😀".into(), "b".into()], false)
        );
        assert_eq!(lines("😀猫", 0, 8), (vec!["😀".into(), "猫".into()], false));
    }

    #[test]
    fn caps_visible_lines_and_marks_the_remainder() {
        assert_eq!(
            lines("one two three", 5, 2),
            (vec!["one ".into(), "two ".into()], true)
        );
        assert_eq!(lines("one", 3, 1), (vec!["one".into()], false));
    }
}
