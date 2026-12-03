use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Hit {
    pub(crate) row: usize,
    pub(crate) occurrence: usize,
}

#[derive(Default)]
pub(crate) struct Rows {
    grouped: bool,
    spans: Vec<Range<usize>>,
    occurrence: Option<usize>,
}

impl Rows {
    pub(crate) fn new(grouped: bool) -> Self {
        Self {
            grouped,
            ..Self::default()
        }
    }

    pub(crate) fn from_hits<T>(
        hits: &[T],
        grouped: bool,
        same_display_row: impl Fn(&T, &T) -> bool,
    ) -> Self {
        let mut rows = Self::new(grouped);
        let mut first = None;
        for hit in hits {
            if rows.append(grouped && first.is_some_and(|prior| same_display_row(prior, hit))) {
                first = Some(hit);
            }
        }
        rows
    }

    pub(crate) fn row_count(&self) -> usize {
        self.spans.len()
    }

    pub(crate) fn is_grouped(&self) -> bool {
        self.grouped
    }

    pub(crate) fn storage_bytes(&self) -> usize {
        self.spans.capacity() * size_of::<Range<usize>>()
    }

    pub(crate) fn spans(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.spans.iter().cloned()
    }

    pub(crate) fn span(&self, row: usize) -> Option<Range<usize>> {
        self.spans.get(row).cloned()
    }

    pub(crate) fn cursor_row(&self) -> Option<usize> {
        let occurrence = self.occurrence?;
        Some(self.spans.partition_point(|span| span.end <= occurrence))
    }

    pub(crate) fn open_boundary(&mut self, row: usize, backward: bool) -> Option<Hit> {
        let span = self.spans.get(row)?;
        let occurrence = if backward { span.end - 1 } else { span.start };
        self.occurrence = Some(occurrence);
        Some(Hit { row, occurrence })
    }

    pub(crate) fn first_occurrence(&self, row: usize) -> Option<usize> {
        self.spans.get(row).map(|span| span.start)
    }

    pub(crate) fn append(&mut self, same_source_line: bool) -> bool {
        if self.grouped
            && same_source_line
            && let Some(last) = self.spans.last_mut()
        {
            last.end += 1;
            return false;
        }
        let next = self.occurrence_count();
        self.spans.push(next..next + 1);
        true
    }

    fn occurrence_count(&self) -> usize {
        self.spans.last().map_or(0, |span| span.end)
    }

    pub(crate) fn open(&mut self, row: usize) -> Option<usize> {
        let span = self.spans.get(row)?;
        let index = self
            .occurrence
            .filter(|index| span.contains(index))
            .unwrap_or(span.start);
        self.occurrence = Some(index);
        Some(index)
    }

    pub(crate) fn open_at(&mut self, row: usize, within_row: usize) -> Option<usize> {
        let span = self.spans.get(row)?;
        if within_row >= span.len() {
            return None;
        }
        let occurrence = span.start + within_row;
        self.occurrence = Some(occurrence);
        Some(occurrence)
    }

    pub(crate) fn step(&mut self, row: Option<usize>, backward: bool) -> Option<Hit> {
        let last = self.occurrence_count().checked_sub(1)?;
        let current = row.and_then(|row| self.spans.get(row));
        let occurrence = match current {
            Some(span) => match if self.grouped {
                self.occurrence.filter(|index| span.contains(index))
            } else {
                Some(span.start)
            } {
                Some(0) if backward => last,
                Some(index) if backward => index - 1,
                Some(index) if index == last => 0,
                Some(index) => index + 1,
                None if backward => span.end - 1,
                None => span.start,
            },
            None if backward => last,
            None => 0,
        };
        self.occurrence = Some(occurrence);
        Some(Hit {
            row: self.spans.partition_point(|span| span.end <= occurrence),
            occurrence,
        })
    }

    pub(crate) fn remove<T>(&mut self, hits: &mut Vec<T>, rows: &[usize]) -> bool {
        if hits.len() != self.occurrence_count()
            || rows.is_empty()
            || rows.last().is_some_and(|&row| row >= self.spans.len())
            || rows.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return false;
        }
        let mut deleted = rows.iter().map(|&row| &self.spans[row]).peekable();
        let mut hit = 0;
        hits.retain(|_| {
            if deleted.peek().is_some_and(|span| span.end == hit) {
                deleted.next();
            }
            let keep = deleted.peek().is_none_or(|span| !span.contains(&hit));
            hit += 1;
            keep
        });
        let mut deleted = rows.iter().copied().peekable();
        let mut row = 0;
        let mut removed_hits = 0;
        self.spans.retain_mut(|span| {
            let remove = deleted.next_if_eq(&row).is_some();
            if remove {
                removed_hits += span.len();
            } else {
                span.start -= removed_hits;
                span.end -= removed_hits;
            }
            row += 1;
            !remove
        });
        compact(hits);
        compact(&mut self.spans);
        self.occurrence = None;
        true
    }
}

fn compact<T>(rows: &mut Vec<T>) {
    if rows.is_empty() {
        *rows = Vec::new();
    } else if rows.len() <= rows.capacity() / 2 {
        rows.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_later_hits_with_the_first_preview_in_the_display_row() {
        let rows = Rows::from_hits(&[2, 5, 8, 20, 22], true, |first, next| next - first <= 4);
        assert_eq!(rows.spans().collect::<Vec<_>>(), [0..2, 2..3, 3..5]);
    }

    #[test]
    fn groups_only_adjacent_hits_in_the_same_source_line() {
        let hits = [(1, 1), (1, 1), (1, 2), (2, 2), (2, 2), (1, 1)];
        let rows = Rows::from_hits(&hits, true, |a, b| a == b);
        assert!(rows.is_grouped());
        assert_eq!(rows.row_count(), 4);
        assert_eq!(
            rows.spans().map(|span| span.start).collect::<Vec<_>>(),
            [0, 2, 3, 5]
        );
        assert_eq!(rows.first_occurrence(2), Some(3));
        assert!(rows.storage_bytes() >= 4 * size_of::<Range<usize>>());
        let separate = Rows::from_hits(&hits, false, |a, b| a == b);
        assert_eq!(
            separate.spans().map(|span| span.start).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
        let mut separate = separate;
        assert_eq!(
            separate.step(Some(0), false),
            Some(Hit {
                row: 1,
                occurrence: 1
            })
        );
    }

    #[test]
    fn next_previous_visit_every_exact_occurrence_and_wrap() {
        let mut rows = Rows::from_hits(&[1, 1, 2, 3, 3], true, |a, b| a == b);
        assert_eq!(
            rows.step(None, false),
            Some(Hit {
                row: 0,
                occurrence: 0
            })
        );
        assert_eq!(
            rows.step(Some(0), false),
            Some(Hit {
                row: 0,
                occurrence: 1
            })
        );
        assert_eq!(rows.open(0), Some(1));
        assert_eq!(
            rows.step(Some(0), false),
            Some(Hit {
                row: 1,
                occurrence: 2
            })
        );
        assert_eq!(
            rows.step(Some(2), true),
            Some(Hit {
                row: 2,
                occurrence: 4
            })
        );
        assert_eq!(
            rows.step(Some(2), false),
            Some(Hit {
                row: 0,
                occurrence: 0
            })
        );
        assert_eq!(
            rows.step(Some(0), true),
            Some(Hit {
                row: 2,
                occurrence: 4
            })
        );
        assert_eq!(rows.open(1), Some(2));
    }

    #[test]
    fn streaming_hits_expand_the_current_line_without_moving_its_cursor() {
        let mut rows = Rows::new(true);
        assert!(rows.append(false));
        assert_eq!(rows.open(0), Some(0));
        assert!(!rows.append(true));
        assert!(!rows.append(true));
        assert!(rows.append(false));
        assert_eq!(rows.row_count(), 2);
        assert_eq!(
            rows.step(Some(0), false),
            Some(Hit {
                row: 0,
                occurrence: 1
            })
        );
        assert_eq!(
            rows.step(Some(0), false),
            Some(Hit {
                row: 0,
                occurrence: 2
            })
        );
        assert_eq!(
            rows.step(Some(0), false),
            Some(Hit {
                row: 1,
                occurrence: 3
            })
        );
    }

    #[test]
    fn removing_a_display_line_drops_all_of_its_occurrences_and_keeps_neighbors() {
        let mut hits = vec![1, 1, 2, 3, 3, 3, 4, 5, 5];
        let mut rows = Rows::from_hits(&hits, true, |a, b| a == b);
        assert!(!rows.remove(&mut hits, &[2, 1]));
        assert!(!rows.remove(&mut hits, &[5]));
        assert!(rows.remove(&mut hits, &[1, 2, 4]));
        assert_eq!(hits, [1, 1, 4]);
        assert_eq!(
            rows.spans().map(|span| span.start).collect::<Vec<_>>(),
            [0, 2]
        );
        assert_eq!(rows.open_at(0, 1), Some(1));
        assert_eq!(rows.open_at(0, 2), None);
        assert_eq!(rows.open(1), Some(2));
        assert!(rows.remove(&mut hits, &[0, 1]));
        assert_eq!(hits.capacity(), 0);
        assert_eq!(rows.storage_bytes(), 0);
        assert_eq!(rows.step(None, true), None);
    }
}
