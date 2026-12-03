use super::result_file_fold::{Anchor, FileView};
use super::result_selection::{Selection, Viewport};

/// Display anchors are ephemeral during a projection change. Completed
/// search/refinement snapshots can retain their matching native selection.
pub(crate) struct Anchors {
    caret: Option<Anchor>,
    rows: Vec<Anchor>,
    viewport: Option<(Anchor, u16)>,
    entire_group: bool,
}

impl Anchors {
    pub(crate) fn capture(view: Option<&FileView>, selection: &Selection) -> Self {
        let anchor = |index| match view {
            Some(view) => view.anchor(index),
            None => Some(Anchor::Match(index)),
        };
        Self::from_native(selection, anchor, anchor)
    }

    pub(crate) fn capture_for_flat(
        view: &FileView,
        selection: &Selection,
        active: Option<usize>,
    ) -> Self {
        let anchor = |index| {
            active
                .filter(|logical| {
                    view.matches_under_header(index)
                        .is_some_and(|range| range.contains(logical))
                })
                .map(Anchor::Match)
                .or_else(|| view.anchor(index))
        };
        Self::from_native(selection, anchor, |index| view.anchor(index))
    }

    fn from_native(
        selection: &Selection,
        anchor: impl Fn(usize) -> Option<Anchor>,
        top_anchor: impl Fn(usize) -> Option<Anchor>,
    ) -> Self {
        let viewport = selection.viewport().and_then(|viewport| {
            top_anchor(viewport.top_row).map(|top| (top, viewport.horizontal))
        });
        Self {
            viewport,
            entire_group: selection.entire_group(),
            caret: selection.caret().and_then(&anchor),
            rows: selection
                .rows()
                .iter()
                .copied()
                .filter_map(anchor)
                .collect(),
        }
    }

    pub(crate) fn restore(&self, view: Option<&FileView>, logical_count: usize) -> Selection {
        let visible = |anchor| match view {
            Some(view) => view.resolve(anchor),
            None => Some(logical(anchor)),
        };
        let viewport = self.viewport.and_then(|(top, horizontal)| {
            visible(top).map(|top_row| Viewport {
                top_row,
                horizontal,
            })
        });
        Selection::new(
            self.caret.and_then(visible),
            self.rows.iter().copied().filter_map(visible),
            view.map_or(logical_count, FileView::row_count),
        )
        .with_viewport(viewport)
        .with_entire_group(self.entire_group)
    }
}

/// Folded file headers map to every child for line copy or removal and to one
/// child for pathname actions. The caret remains a single logical row.
pub(crate) fn logical_selection(
    view: Option<&FileView>,
    selection: &Selection,
    logical_count: usize,
    all_children: bool,
) -> Selection {
    let Some(view) = view else {
        return selection.clone();
    };
    Selection::new(
        selection
            .caret()
            .and_then(|row| view.anchor(row))
            .map(logical),
        view.selected_matches(selection.rows().iter().copied(), all_children),
        logical_count,
    )
}

fn logical(anchor: Anchor) -> usize {
    match anchor {
        Anchor::File(index) | Anchor::Match(index) => index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_explicit_whole_group_intent_without_promoting_visible_selection() {
        let view = FileView::new(4, |a, b| a / 2 == b / 2, |_| true);
        let visible = Selection::new(Some(0), 0..view.row_count(), view.row_count());
        assert!(
            !Anchors::capture(Some(&view), &visible)
                .restore(None, 4)
                .entire_group()
        );
        let entire = visible.with_entire_group(true);
        assert!(
            Anchors::capture(Some(&view), &entire)
                .restore(None, 4)
                .entire_group()
        );
    }

    #[test]
    fn projects_viewport_independently_of_the_selected_caret() {
        let sources = [1, 1, 2, 2, 3, 3];
        let mut view = FileView::new(sources.len(), |a, b| sources[a] == sources[b], |_| false);
        let grouped = Selection::one(6).with_viewport(Some(Viewport {
            top_row: 4,
            horizontal: 390,
        }));
        let anchors = Anchors::capture(Some(&view), &grouped);
        assert!(view.toggle_header(0));
        let folded = anchors.restore(Some(&view), sources.len());
        assert_eq!(folded.caret(), Some(4));
        assert_eq!(
            folded.viewport(),
            Some(Viewport {
                top_row: 2,
                horizontal: 390
            })
        );

        let header = Selection::one(4).with_viewport(Some(Viewport {
            top_row: 4,
            horizontal: 270,
        }));
        let flat = Anchors::capture_for_flat(&view, &header, Some(5)).restore(None, sources.len());
        assert_eq!(flat.caret(), Some(5));
        assert_eq!(
            flat.viewport(),
            Some(Viewport {
                top_row: 4,
                horizontal: 270
            })
        );
    }

    #[test]
    fn disabling_file_mode_keeps_the_exact_logical_caret_under_a_header() {
        let sources = [1, 1, 2, 2];
        let view = FileView::new(sources.len(), |a, b| sources[a] == sources[b], |_| true);
        let selection = Selection::new(Some(1), [0, 1], view.row_count());
        let flat = Anchors::capture_for_flat(&view, &selection, Some(3)).restore(None, 4);
        assert_eq!(flat.caret(), Some(3));
        assert_eq!(flat.rows(), [0, 3]);
        let no_active = Anchors::capture_for_flat(&view, &selection, None).restore(None, 4);
        assert_eq!(no_active.caret(), Some(2));
    }

    #[test]
    fn keeps_native_selection_in_sync_through_folds_and_flat_mode() {
        let sources = [1, 1, 2, 2];
        let mut view = FileView::new(sources.len(), |a, b| sources[a] == sources[b], |_| false);
        let selection = Selection::new(Some(4), [1, 4, 5], view.row_count());
        let anchors = Anchors::capture(Some(&view), &selection);
        assert!(view.toggle_header(3));
        let folded = anchors.restore(Some(&view), sources.len());
        assert_eq!(folded.caret(), Some(3));
        assert_eq!(folded.rows(), [1, 3]);
        assert_eq!(
            logical_selection(Some(&view), &folded, 4, true).rows(),
            [0, 2, 3]
        );
        assert_eq!(
            logical_selection(Some(&view), &folded, 4, false).rows(),
            [0, 2]
        );

        let flat = anchors.restore(None, sources.len());
        assert_eq!(flat.caret(), Some(2));
        assert_eq!(flat.rows(), [0, 2, 3]);
        assert!(view.reveal_match(2));
        let restored = Anchors::capture(None, &flat).restore(Some(&view), 4);
        assert_eq!(restored, selection);
    }
}
