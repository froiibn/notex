use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::Hash;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Viewport {
    pub(crate) top_row: usize,
    pub(crate) horizontal: u16,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Selection {
    caret: Option<usize>,
    rows: Vec<usize>,
    viewport: Option<Viewport>,
    entire_group: bool,
}

impl Selection {
    pub(crate) fn new(
        caret: Option<usize>,
        rows: impl IntoIterator<Item = usize>,
        count: usize,
    ) -> Self {
        let mut rows: Vec<_> = rows.into_iter().filter(|&row| row < count).collect();
        rows.sort_unstable();
        rows.dedup();
        Self {
            caret: caret.filter(|&row| row < count),
            rows,
            viewport: None,
            entire_group: false,
        }
    }

    pub(crate) fn one(index: usize) -> Self {
        Self {
            caret: Some(index),
            rows: vec![index],
            viewport: None,
            entire_group: false,
        }
    }

    pub(crate) fn with_entire_group(mut self, entire_group: bool) -> Self {
        self.entire_group = entire_group;
        self
    }

    pub(crate) fn entire_group(&self) -> bool {
        self.entire_group
    }

    pub(crate) fn with_viewport(mut self, viewport: Option<Viewport>) -> Self {
        self.viewport = viewport;
        self
    }

    pub(crate) fn viewport(&self) -> Option<Viewport> {
        self.viewport
    }

    pub(crate) fn caret(&self) -> Option<usize> {
        self.caret
    }

    pub(crate) fn rows(&self) -> &[usize] {
        &self.rows
    }

    pub(crate) fn with_caret_fallback(mut self) -> Self {
        if self.rows.is_empty()
            && let Some(caret) = self.caret
        {
            self.rows.push(caret);
        }
        self
    }

    pub(crate) fn primary(&self) -> Option<usize> {
        self.caret
            .filter(|index| self.rows.binary_search(index).is_ok())
            .or_else(|| self.rows.first().copied())
    }

    pub(crate) fn primary_or_caret(&self) -> Option<usize> {
        self.primary().or(self.caret)
    }

    pub(crate) fn navigation_row(&self) -> Option<usize> {
        self.rows.first().map(|&first| self.caret.unwrap_or(first))
    }

    pub(crate) fn storage_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<usize>()
    }
}

pub(crate) fn copy_row_indices(
    selected: &Selection,
    count: usize,
    entire_source: bool,
) -> impl Iterator<Item = usize> + '_ {
    let rows = if entire_source { &[] } else { selected.rows() };
    let end = if entire_source { count } else { 0 };
    (0..end).chain(rows.iter().copied())
}

pub(crate) fn join_rows<'a>(lines: impl IntoIterator<Item = &'a str>) -> String {
    let mut output = String::new();
    for line in lines {
        if line.contains('\0') {
            output.push_str(&line.replace('\0', "␀"));
        } else {
            output.push_str(line);
        }
        output.push_str("\r\n");
    }
    output
}

pub(crate) fn source_excerpt(raw: &str, leading: bool, trailing: bool) -> String {
    let mut text = String::with_capacity(raw.len() + 6);
    if leading {
        text.push('…');
    }
    if raw.contains('\0') {
        text.push_str(&raw.replace('\0', "␀"));
    } else {
        text.push_str(raw);
    }
    if trailing {
        text.push('…');
    }
    text
}

pub(crate) fn unique_lines<'a, K: Eq + Hash>(
    lines: impl IntoIterator<Item = (K, &'a str)>,
) -> String {
    let mut seen = HashSet::new();
    join_rows(
        lines
            .into_iter()
            .filter_map(|(key, line)| seen.insert(key).then_some(line)),
    )
}

pub(crate) fn ordered_unique_by<T>(
    values: impl IntoIterator<Item = T>,
    compare: impl Fn(&T, &T) -> Ordering,
) -> Vec<T> {
    let mut indexed: Vec<_> = values.into_iter().enumerate().collect();
    indexed.sort_by(|left, right| compare(&left.1, &right.1));
    indexed.dedup_by(|left, right| compare(&left.1, &right.1).is_eq());
    indexed.sort_unstable_by_key(|entry| entry.0);
    indexed.into_iter().map(|(_, value)| value).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caret_and_selected_rows_have_separate_meanings() {
        let selection = Selection::new(Some(3), [0, 2, 2, 7, 50], 8);
        assert_eq!(selection.caret(), Some(3));
        assert_eq!(selection.rows(), &[0, 2, 7]);
        assert_eq!(selection.primary(), Some(0));
        assert_eq!(selection.navigation_row(), Some(3));
        assert!(selection.storage_bytes() >= 3 * size_of::<usize>());

        let no_selection = Selection::new(Some(3), [], 8);
        assert_eq!(no_selection.primary(), None);
        assert_eq!(no_selection.primary_or_caret(), Some(3));
        assert_eq!(no_selection.navigation_row(), None);
        assert_eq!(selection.primary_or_caret(), Some(0));
        assert_eq!(Selection::one(7).primary(), Some(7));
    }

    #[test]
    fn caret_is_only_a_source_target_without_selected_rows() {
        let selected = Selection::new(Some(3), [0, 2], 8).with_caret_fallback();
        assert_eq!(selected.rows(), &[0, 2]);
        let caret = Selection::new(Some(3), [], 8);
        assert!(caret.rows().is_empty());
        assert_eq!(caret.with_caret_fallback().rows(), &[3]);
        assert!(Selection::default().with_caret_fallback().rows().is_empty());
    }

    #[test]
    fn folded_summary_copies_each_logical_row_independently_of_selection() {
        let selected = Selection::new(Some(3), [2, 3], 6);
        assert_eq!(
            copy_row_indices(&selected, 6, false).collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(
            copy_row_indices(&selected, 6, true).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
        assert!(
            copy_row_indices(&Selection::default(), 0, true)
                .next()
                .is_none()
        );
    }

    #[test]
    fn clipboard_lines_preserve_order_unicode_and_a_final_newline() {
        assert_eq!(
            join_rows(["가나다", "猫\0B", "가나다"]),
            "가나다\r\n猫␀B\r\n가나다\r\n"
        );
        assert_eq!(unique_lines([(1, "a"), (1, "a"), (2, "a")]), "a\r\na\r\n");
        assert!(join_rows(std::iter::empty()).is_empty());
        assert_eq!(source_excerpt(" \t猫\0  ", true, true), "… \t猫␀  …");
        assert_eq!(source_excerpt("  \tkey  ", false, false), "  \tkey  ");
    }

    #[test]
    fn exact_duplicate_paths_preserve_case_distinctions_and_selection_order() {
        let paths = ["B.txt", "A.TXT", "B.txt", "猫", "a.txt", "猫"];
        assert_eq!(
            ordered_unique_by(paths, Ord::cmp),
            ["B.txt", "A.TXT", "猫", "a.txt"]
        );
    }
}
