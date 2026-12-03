use std::mem::size_of;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum VisibleRow {
    File { first: usize, folded: bool },
    Match(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Anchor {
    File(usize),
    Match(usize),
}

#[derive(Debug, Eq, PartialEq)]
struct Block {
    matches: Range<usize>,
    visible: usize,
    folded: bool,
}

impl Block {
    fn visible_end(&self) -> usize {
        self.visible + 1 + if self.folded { 0 } else { self.matches.len() }
    }
}

/// Projects nested file headings without changing the order or identity of
/// the logical Finder rows (one logical row can own several raw occurrences).
#[derive(Debug, Default)]
pub(crate) struct FileView {
    blocks: Vec<Block>,
}

impl FileView {
    pub(crate) fn new(
        match_rows: usize,
        same_source: impl Fn(usize, usize) -> bool,
        folded: impl Fn(usize) -> bool,
    ) -> Self {
        let mut blocks = Vec::new();
        if match_rows > 0 {
            let mut start = 0;
            let mut visible = 0;
            for end in 1..=match_rows {
                if end < match_rows && same_source(end - 1, end) {
                    continue;
                }
                let block = Block {
                    matches: start..end,
                    visible,
                    folded: folded(start),
                };
                visible = block.visible_end();
                blocks.push(block);
                start = end;
            }
        }
        Self { blocks }
    }

    pub(crate) fn row_count(&self) -> usize {
        self.blocks.last().map_or(0, Block::visible_end)
    }

    pub(crate) fn storage_bytes(&self) -> usize {
        self.blocks.capacity() * size_of::<Block>()
    }

    pub(crate) fn row(&self, index: usize) -> Option<VisibleRow> {
        let block = self.blocks.get(self.visible_block(index)?)?;
        if index == block.visible {
            Some(VisibleRow::File {
                first: block.matches.start,
                folded: block.folded,
            })
        } else {
            Some(VisibleRow::Match(
                block.matches.start + index - block.visible - 1,
            ))
        }
    }

    pub(crate) fn anchor(&self, visible: usize) -> Option<Anchor> {
        self.row(visible).map(|row| match row {
            VisibleRow::File { first, .. } => Anchor::File(first),
            VisibleRow::Match(logical) => Anchor::Match(logical),
        })
    }

    pub(crate) fn resolve(&self, anchor: Anchor) -> Option<usize> {
        match anchor {
            Anchor::File(logical) => self.header_for(logical),
            Anchor::Match(logical) => self.visible_for(logical),
        }
    }

    pub(crate) fn matches_under_header(&self, visible: usize) -> Option<Range<usize>> {
        let block = &self.blocks[self.visible_block(visible)?];
        (block.visible == visible).then(|| block.matches.clone())
    }

    pub(crate) fn header_for(&self, logical: usize) -> Option<usize> {
        let block = &self.blocks[self.logical_block(logical)?];
        Some(block.visible)
    }

    pub(crate) fn visible_for(&self, logical: usize) -> Option<usize> {
        let block = &self.blocks[self.logical_block(logical)?];
        if block.folded {
            Some(block.visible)
        } else {
            Some(block.visible + 1 + logical - block.matches.start)
        }
    }

    pub(crate) fn toggle_header(&mut self, index: usize) -> bool {
        let Some(block) = self.visible_block(index) else {
            return false;
        };
        if self.blocks[block].visible != index {
            return false;
        }
        self.blocks[block].folded = !self.blocks[block].folded;
        self.reflow_after(block);
        true
    }

    pub(crate) fn reveal_match(&mut self, logical: usize) -> bool {
        let Some(block) = self.logical_block(logical) else {
            return false;
        };
        if !self.blocks[block].folded {
            return false;
        }
        self.blocks[block].folded = false;
        self.reflow_after(block);
        true
    }

    pub(crate) fn set_all(&mut self, folded: bool) -> bool {
        if self.blocks.iter().all(|block| block.folded == folded) {
            return false;
        }
        let mut visible = 0;
        for block in &mut self.blocks {
            block.folded = folded;
            block.visible = visible;
            visible = block.visible_end();
        }
        true
    }

    pub(crate) fn folded_sources(&self) -> impl Iterator<Item = usize> + '_ {
        self.blocks
            .iter()
            .filter(|block| block.folded)
            .map(|block| block.matches.start)
    }

    /// A selected file header acts on its descendants. For pathname-only
    /// actions its first result suffices. Native selection supplies visible
    /// indexes in ascending order but the output also tolerates duplicates.
    pub(crate) fn selected_matches(
        &self,
        indexes: impl IntoIterator<Item = usize>,
        all_children: bool,
    ) -> Vec<usize> {
        let mut matches = Vec::new();
        for index in indexes {
            let Some(block) = self.visible_block(index).map(|index| &self.blocks[index]) else {
                continue;
            };
            if index == block.visible && all_children {
                matches.extend(block.matches.clone());
            } else {
                matches.push(block.matches.start + (index - block.visible).saturating_sub(1));
            }
        }
        matches.sort_unstable();
        matches.dedup();
        matches
    }

    fn visible_block(&self, index: usize) -> Option<usize> {
        let block = self
            .blocks
            .partition_point(|block| block.visible <= index)
            .checked_sub(1)?;
        (index < self.blocks[block].visible_end()).then_some(block)
    }

    fn logical_block(&self, index: usize) -> Option<usize> {
        let block = self
            .blocks
            .partition_point(|block| block.matches.start <= index)
            .checked_sub(1)?;
        self.blocks[block].matches.contains(&index).then_some(block)
    }

    fn reflow_after(&mut self, index: usize) {
        let mut visible = self.blocks[index].visible_end();
        for block in &mut self.blocks[index + 1..] {
            block.visible = visible;
            visible = block.visible_end();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixed() -> FileView {
        let sources = [1, 1, 1, 2, 2, 3];
        FileView::new(
            sources.len(),
            |left, right| sources[left] == sources[right],
            |row| sources[row] == 1 || sources[row] == 3,
        )
    }

    #[test]
    fn maps_visible_and_hidden_children_to_exact_logical_rows() {
        let view = mixed();
        assert_eq!(view.row_count(), 5);
        assert_eq!(view.storage_bytes() % size_of::<Block>(), 0);
        assert_eq!(
            view.row(0),
            Some(VisibleRow::File {
                first: 0,
                folded: true
            })
        );
        assert_eq!(
            view.row(1),
            Some(VisibleRow::File {
                first: 3,
                folded: false
            })
        );
        assert_eq!(view.row(2), Some(VisibleRow::Match(3)));
        assert_eq!(view.row(3), Some(VisibleRow::Match(4)));
        assert_eq!(
            view.row(4),
            Some(VisibleRow::File {
                first: 5,
                folded: true
            })
        );
        assert_eq!(view.row(5), None);
        assert_eq!(view.header_for(4), Some(1));
        assert_eq!(view.matches_under_header(1), Some(3..5));
        assert_eq!(view.matches_under_header(3), None);
        assert_eq!(view.visible_for(2), Some(0));
        assert_eq!(view.visible_for(4), Some(3));
        assert_eq!(view.visible_for(6), None);
        assert_eq!(view.folded_sources().collect::<Vec<_>>(), [0, 5]);
    }

    #[test]
    fn toggles_only_file_headers_and_reveals_a_navigation_target() {
        let mut view = mixed();
        assert!(!view.toggle_header(2));
        assert!(!view.toggle_header(99));
        assert!(view.toggle_header(1));
        assert_eq!(view.row_count(), 3);
        assert_eq!(view.visible_for(5), Some(2));
        assert!(view.reveal_match(2));
        assert!(!view.reveal_match(1));
        assert_eq!(view.row_count(), 6);
        assert_eq!(view.visible_for(2), Some(3));
        assert_eq!(view.row(3), Some(VisibleRow::Match(2)));
        assert_eq!(view.header_for(4), Some(4));
        assert!(view.set_all(true));
        assert!(!view.set_all(true));
        assert_eq!(view.row_count(), 3);
        assert!(view.set_all(false));
        assert!(!view.set_all(false));
        assert_eq!(view.row_count(), 9);
        assert_eq!(view.visible_for(5), Some(8));
    }

    #[test]
    fn logical_anchors_survive_visibility_changes_and_separate_result_sets() {
        let mut view = mixed();
        let file = view.anchor(1).unwrap();
        let child = view.anchor(3).unwrap();
        assert_eq!(file, Anchor::File(3));
        assert_eq!(child, Anchor::Match(4));
        assert!(view.toggle_header(1));
        assert_eq!(view.resolve(file), Some(1));
        assert_eq!(view.resolve(child), Some(1));

        let mut refinement = FileView::new(2, |_, _| false, |_| false);
        assert!(refinement.toggle_header(0));
        assert_eq!(refinement.resolve(child), None);
        assert_eq!(view.resolve(child), Some(1));

        assert!(view.reveal_match(0));
        assert!(view.reveal_match(4));
        assert_eq!(view.resolve(file), Some(4));
        assert_eq!(view.resolve(child), Some(6));
    }

    #[test]
    fn expands_headers_for_removal_or_copy_but_keeps_path_actions_compact() {
        let view = mixed();
        assert_eq!(
            view.selected_matches([4, 0, 3, 1, 0, 99], true),
            [0, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            view.selected_matches([4, 0, 3, 1, 0, 99], false),
            [0, 3, 4, 5]
        );
        assert!(FileView::default().selected_matches([0], true).is_empty());
    }
}
