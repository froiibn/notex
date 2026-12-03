use std::ops::Range;

pub(crate) fn clip_utf8(bytes: &[u8]) -> Option<(&str, Range<usize>)> {
    let start = bytes
        .iter()
        .take_while(|byte| **byte & 0xc0 == 0x80)
        .count();
    let remaining = &bytes[start..];
    let end = match std::str::from_utf8(remaining) {
        Ok(text) => return Some((text, start..bytes.len())),
        Err(error) if error.error_len().is_none() => start + error.valid_up_to(),
        Err(_) => return None,
    };
    Some((std::str::from_utf8(&bytes[start..end]).ok()?, start..end))
}

/// Keep the original start-of-line excerpt until a hit would be clipped.
/// A later hit gets a bounded context window at UTF-8 character boundaries.
pub(crate) fn window(line: &str, hit: &Range<usize>, limit: usize) -> Range<usize> {
    let bounded_end = |text: &str| {
        text.char_indices()
            .nth(limit)
            .map_or(text.len(), |(index, _)| index)
    };
    let first_end = bounded_end(line);
    if first_end == line.len() || hit.end < first_end || hit.end == first_end && !hit.is_empty() {
        return 0..first_end;
    }
    let at = line.floor_char_boundary(hit.start.min(line.len()));
    let start = line[..at]
        .char_indices()
        .rev()
        .take(limit / 3)
        .last()
        .map_or(at, |(index, _)| index);
    start..start + bounded_end(&line[start..])
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Mark {
    pub(crate) units: Range<usize>,
    pub(crate) occurrence: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Preview {
    source_start: usize,
    source_len: usize,
    copy_start: usize,
    label_start: usize,
}

impl Preview {
    pub(crate) fn new(
        source_start: usize,
        raw: &str,
        trimmed: bool,
        leading_ellipsis: bool,
        label_prefix_units: usize,
    ) -> Option<Self> {
        // The clipboard excerpt substitutes visible characters for embedded
        // NULs, so its byte coordinates are not usable in that case.
        if raw.contains('\0') {
            return None;
        }
        let (trim, visible) = if trimmed {
            (raw.len() - raw.trim_start().len(), raw.trim())
        } else {
            (0, raw)
        };
        let leading = usize::from(leading_ellipsis);
        Some(Self {
            source_start: source_start + trim,
            source_len: visible.len(),
            copy_start: leading * '…'.len_utf8() + trim,
            label_start: label_prefix_units + leading,
        })
    }

    /// Keep hits on the same visible row when they fit its first excerpt.
    /// If neither excerpt can display a hit, its exact keyboard target still
    /// lives in the current logical row.
    pub(crate) fn can_share(self, incoming: Option<Self>, hit: &Range<usize>) -> bool {
        let visible_end = self.source_start + self.source_len;
        (hit.start >= self.source_start && hit.end <= visible_end)
            || incoming.is_none_or(|preview| preview.overlap(hit).is_none())
    }

    fn overlap(self, hit: &Range<usize>) -> Option<Range<usize>> {
        if hit.start > hit.end {
            return None;
        }
        let start = hit.start.max(self.source_start);
        let end = hit.end.min(self.source_start + self.source_len);
        (start < end || start == end && hit.is_empty()).then_some(start..end)
    }

    pub(crate) fn project(
        self,
        copied_line: &str,
        source_hit: &Range<usize>,
        occurrence: usize,
    ) -> Option<Mark> {
        let overlap = self.overlap(source_hit)?;
        let visible = copied_line.get(self.copy_start..self.copy_start + self.source_len)?;
        let start_byte = overlap.start - self.source_start;
        let end_byte = overlap.end - self.source_start;
        let units_before = visible.get(..start_byte)?.encode_utf16().count();
        let units_hit = visible.get(start_byte..end_byte)?.encode_utf16().count();
        let start = self.label_start + units_before;
        Some(Mark {
            units: start..start + units_hit,
            occurrence,
        })
    }
}

impl Mark {
    pub(crate) fn on_line(&self, line: &Range<usize>, last: bool) -> Option<Range<usize>> {
        if self.units.is_empty() {
            let position = self.units.start;
            return (line.contains(&position) || last && position == line.end)
                .then_some(position..position);
        }
        let start = self.units.start.max(line.start);
        let end = self.units.end.min(line.end);
        (start < end).then_some(start..end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_nearby_preview_and_centers_far_unicode_hits() {
        let text = format!("start {} key {}", "가🧪".repeat(200), "終".repeat(200));
        let near = 0..5;
        let far = text.find("key").unwrap();
        assert_eq!(text[window(&text, &near, 160)].chars().count(), 160);
        let range = window(&text, &(far..far + 3), 160);
        assert!(range.start > 0 && range.start < far);
        assert_eq!(text[range.clone()].chars().count(), 160);
        assert!(text[range].contains("key"));
        let end = text.len();
        let zero = window(&text, &(end..end), 160);
        assert_eq!(zero.end, end);
        assert!(text.is_char_boundary(zero.start));
    }

    #[test]
    fn shares_only_a_preview_that_covers_new_visible_hits() {
        let first = Preview::new(10, "first rest", false, false, 0).unwrap();
        let second = Preview::new(18, "new and rest", false, false, 0).unwrap();
        assert!(first.can_share(Some(second), &(18..20)));
        assert!(!first.can_share(Some(second), &(18..22)));
        assert!(!first.can_share(Some(second), &(22..25)));
        assert!(first.can_share(None, &(22..25)));
        assert!(first.can_share(Some(second), &(55..55)));
        let long = 18..100;
        assert!(!first.can_share(Some(second), &long));
        let marked = second.project("new and rest", &long, 0).unwrap();
        assert_eq!(marked.units, 0..12);
    }

    #[test]
    fn projects_utf8_boundaries_to_the_rendered_utf16_label() {
        let raw = " \t가😀 key\t猫 ";
        let copy = format!("…{raw}…");
        let preview = Preview::new(100, raw, true, true, 7).unwrap();
        let emoji = 100 + raw.find('😀').unwrap();
        assert_eq!(
            preview.project(&copy, &(emoji..emoji + '😀'.len_utf8()), 2),
            Some(Mark {
                units: 9..11,
                occurrence: 2
            })
        );
        let key = 100 + raw.find("key").unwrap();
        assert_eq!(
            preview.project(&copy, &(key..key + 3), 3),
            Some(Mark {
                units: 12..15,
                occurrence: 3
            })
        );
        assert!(preview.project(&copy, &(emoji + 1..emoji + 2), 0).is_none());
        assert!(Preview::new(0, "a\0b", false, false, 0).is_none());
    }

    #[test]
    fn clips_hidden_bytes_and_keeps_zero_width_positions() {
        let preview = Preview::new(12, "abc猫", false, false, 4).unwrap();
        assert_eq!(
            preview.project("abc猫…", &(0..14), 0),
            Some(Mark {
                units: 4..6,
                occurrence: 0
            })
        );
        assert!(preview.project("abc猫…", &(0..12), 0).is_none());
        assert!(preview.project("abc猫…", &(18..22), 0).is_none());
        let end = preview.project("abc猫…", &(18..18), 1).unwrap();
        assert_eq!(end.units, 8..8);
        assert_eq!(end.on_line(&(4..8), false), None);
        assert_eq!(end.on_line(&(4..8), true), Some(8..8));
    }

    #[test]
    fn a_wrapped_mark_is_partitioned_at_display_line_boundaries() {
        let mark = Mark {
            units: 6..13,
            occurrence: 2,
        };
        assert_eq!(mark.on_line(&(0..8), false), Some(6..8));
        assert_eq!(mark.on_line(&(8..11), false), Some(8..11));
        assert_eq!(mark.on_line(&(11..17), true), Some(11..13));
        assert_eq!(mark.on_line(&(13..17), true), None);
    }

    #[test]
    fn clipped_previews_keep_complete_unicode_scalars_only() {
        let text = "😀가나다🧪".as_bytes();
        let cut = &text[1..text.len() - 1];
        let (visible, offsets) = clip_utf8(cut).unwrap();
        assert_eq!(visible, "가나다");
        assert_eq!(&cut[offsets], "가나다".as_bytes());
        assert!(clip_utf8(b"x\xffy").is_none());
    }
}
