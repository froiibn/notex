const MAX_GROUPS: usize = 8;
const MAX_RETAINED_ROWS: usize = 20_000;
const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Default)]
pub(crate) struct Size {
    pub(crate) rows: usize,
    pub(crate) bytes: usize,
}

impl Size {
    fn fits(self) -> bool {
        self.rows <= MAX_RETAINED_ROWS && self.bytes <= MAX_RETAINED_BYTES
    }

    fn plus(self, other: Self) -> Self {
        Self {
            rows: self.rows.saturating_add(other.rows),
            bytes: self.bytes.saturating_add(other.bytes),
        }
    }
}

pub(crate) struct Snapshot<T> {
    pub(crate) value: T,
    pub(crate) size: Size,
}

struct Entry<T> {
    title: String,
    snapshot: Option<Snapshot<T>>,
}

/// The displayed group lives with the native results provider. Only inactive
/// snapshots consume the history budget.
pub(crate) struct Groups<T> {
    entries: Vec<Entry<T>>,
    active: Option<usize>,
}

impl<T> Default for Groups<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            active: None,
        }
    }
}

impl<T> Groups<T> {
    pub(crate) fn active(&self) -> Option<usize> {
        self.active
    }

    pub(crate) fn titles(&self) -> impl ExactSizeIterator<Item = &str> {
        self.entries.iter().map(|entry| entry.title.as_str())
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.active = None;
    }

    pub(crate) fn complete(&mut self, title: String, previous: Option<Snapshot<T>>) {
        let _ = self.stash_active(previous);
        self.entries.insert(
            0,
            Entry {
                title,
                snapshot: None,
            },
        );
        self.active = Some(0);
        self.prune();
    }

    pub(crate) fn get(&self, index: usize) -> Option<&T> {
        self.entries
            .get(index)?
            .snapshot
            .as_ref()
            .map(|snapshot| &snapshot.value)
    }

    pub(crate) fn select(&mut self, index: usize, current: Snapshot<T>) -> Option<T> {
        let next = self.entries.get_mut(index)?.snapshot.take()?;
        let removed = self.stash_active(Some(current));
        self.active = Some(index - usize::from(removed.is_some_and(|removed| removed < index)));
        self.prune();
        Some(next.value)
    }

    pub(crate) fn next_after_removal(&self) -> Option<usize> {
        let active = self.active?;
        if active + 1 < self.entries.len() {
            Some(active + 1)
        } else {
            active.checked_sub(1)
        }
    }

    pub(crate) fn remove_active(&mut self) -> Option<T> {
        let next = self.next_after_removal();
        let removed = self.active.take()?;
        self.entries.remove(removed);
        let next = next?;
        let next = next - usize::from(next > removed);
        self.active = Some(next);
        self.entries[next]
            .snapshot
            .take()
            .map(|snapshot| snapshot.value)
    }

    fn stash_active(&mut self, snapshot: Option<Snapshot<T>>) -> Option<usize> {
        let index = self.active.take()?;
        if let Some(snapshot) = snapshot.filter(|snapshot| snapshot.size.fits()) {
            self.entries[index].snapshot = Some(snapshot);
            None
        } else {
            self.entries.remove(index);
            Some(index)
        }
    }

    fn prune(&mut self) {
        while self.entries.len() > MAX_GROUPS || !self.retained_size().fits() {
            let oldest = self
                .entries
                .iter()
                .rposition(|entry| entry.snapshot.is_some())
                .expect("only inactive snapshots are counted");
            self.entries.remove(oldest);
            if let Some(active) = &mut self.active
                && oldest < *active
            {
                *active -= 1;
            }
        }
    }

    fn retained_size(&self) -> Size {
        self.entries
            .iter()
            .filter_map(|entry| entry.snapshot.as_ref())
            .fold(Size::default(), |size, snapshot| size.plus(snapshot.size))
    }
}

pub(crate) fn title(scope: &str, pattern: &str, matches: usize) -> String {
    const MAX_PATTERN_CHARS: usize = 80;
    let mut chars = pattern
        .chars()
        .take_while(|ch| *ch != '\0')
        .map(|ch| if ch.is_control() { ' ' } else { ch });
    let mut preview: String = chars.by_ref().take(MAX_PATTERN_CHARS).collect();
    if chars.next().is_some() {
        preview.push('…');
    }
    crate::ui_text::tr(&format!(
        "{scope} · “{preview}” · {matches} {}",
        if matches == 1 { "match" } else { "matches" }
    ))
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(value: usize, rows: usize, bytes: usize) -> Snapshot<usize> {
        Snapshot {
            value,
            size: Size { rows, bytes },
        }
    }

    #[test]
    fn switches_groups_without_reordering_completion_history() {
        let mut groups = Groups::default();
        groups.complete("A".into(), None);
        groups.complete("B".into(), Some(snapshot(1, 1, 100)));
        groups.complete("C".into(), Some(snapshot(2, 2, 200)));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["C", "B", "A"]);
        assert_eq!(groups.active(), Some(0));
        assert_eq!(groups.get(2), Some(&1));
        assert!(groups.get(0).is_none());
        assert_eq!(groups.select(2, snapshot(3, 3, 300)), Some(1));
        assert_eq!(groups.active(), Some(2));
        assert_eq!(groups.select(0, snapshot(1, 1, 100)), Some(3));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["C", "B", "A"]);
        groups.clear();
        assert_eq!(groups.active(), None);
        assert_eq!(groups.titles().len(), 0);
    }

    #[test]
    fn bounds_groups_rows_and_bytes_and_skips_single_oversized_group() {
        let mut groups = Groups::default();
        groups.complete("A".into(), None);
        groups.complete("B".into(), Some(snapshot(1, 1, 100)));
        groups.complete("C".into(), Some(snapshot(2, MAX_RETAINED_ROWS + 1, 1)));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["C", "A"]);
        assert_eq!(
            groups.select(1, snapshot(3, 1, MAX_RETAINED_BYTES + 1)),
            Some(1)
        );
        assert_eq!(groups.active(), Some(0));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["A"]);

        for group in 0..MAX_GROUPS * 2 {
            groups.complete(group.to_string(), Some(snapshot(group, 1, 1)));
        }
        assert_eq!(groups.titles().len(), MAX_GROUPS);
        groups.complete(
            "large".into(),
            Some(snapshot(100, MAX_RETAINED_ROWS, MAX_RETAINED_BYTES)),
        );
        assert_eq!(groups.titles().len(), 2);
        assert_eq!(groups.select(1, snapshot(101, 1, 1)), Some(100));
        assert_eq!(groups.active(), Some(1));
    }

    #[test]
    fn removes_only_active_group_and_restores_neighbor_snapshot() {
        let mut groups = Groups::default();
        groups.complete("A".into(), None);
        groups.complete("B".into(), Some(snapshot(11, 1, 100)));
        groups.complete("C".into(), Some(snapshot(21, 2, 200)));
        assert_eq!(groups.select(1, snapshot(31, 3, 300)), Some(21));

        assert_eq!(groups.next_after_removal(), Some(2));
        assert_eq!(groups.remove_active(), Some(11));
        assert_eq!(groups.active(), Some(1));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["C", "A"]);
        assert_eq!(groups.retained_size().rows, 3);
        assert_eq!(groups.next_after_removal(), Some(0));
        assert_eq!(groups.remove_active(), Some(31));
        assert_eq!(groups.active(), Some(0));
        assert_eq!(groups.titles().collect::<Vec<_>>(), ["C"]);
        assert_eq!(groups.next_after_removal(), None);
        assert_eq!(groups.remove_active(), None);
        assert_eq!(groups.active(), None);
        assert_eq!(groups.titles().len(), 0);
        assert_eq!(groups.remove_active(), None);
    }

    #[test]
    fn titles_keep_unicode_and_bound_long_or_multiline_queries() {
        let pattern = format!("한\n猫{}\0x", "a".repeat(90));
        let label = title("Files", &pattern, 1);
        assert!(label.starts_with("Files · “한 猫"));
        assert!(label.ends_with("…” · 1 match"));
        assert!(!label.contains('\n'));
    }
}
