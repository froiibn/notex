use super::result_selection::Selection;

pub(crate) struct Removal {
    indices: Vec<usize>,
    next: Option<usize>,
}

impl Removal {
    pub(crate) fn from_selection(selection: &Selection, count: usize) -> Option<Self> {
        let caret = selection.caret().filter(|&row| row < count);
        let mut indices: Vec<_> = selection
            .rows()
            .iter()
            .copied()
            .take_while(|&row| row < count)
            .collect();
        if indices.is_empty() {
            indices.push(caret?);
        }
        let remaining = count - indices.len();
        let next = if remaining == 0 {
            None
        } else {
            let anchor = caret.unwrap_or(indices[0]);
            let removed_before = indices.partition_point(|&row| row < anchor);
            Some((anchor - removed_before).min(remaining - 1))
        };
        Some(Self { indices, next })
    }

    pub(crate) fn indices(&self) -> &[usize] {
        &self.indices
    }

    pub(crate) fn selection(&self) -> Selection {
        self.next.map_or_else(Selection::default, Selection::one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_selected_rows_and_places_caret_at_nearest_survivor() {
        let selection = Selection::new(Some(3), [1, 3], 6);
        let plan = Removal::from_selection(&selection, 6).unwrap();
        assert_eq!(plan.indices(), &[1, 3]);
        assert_eq!(plan.selection(), Selection::one(2));
    }

    #[test]
    fn keeps_unselected_caret_identity_and_falls_back_to_delete_at_caret() {
        let selection = Selection::new(Some(5), [0, 2], 6);
        assert_eq!(
            Removal::from_selection(&selection, 6).unwrap().selection(),
            Selection::one(3)
        );
        let selection = Selection::new(Some(3), [], 4);
        assert_eq!(
            Removal::from_selection(&selection, 4).unwrap().selection(),
            Selection::one(2)
        );
        assert!(Removal::from_selection(&Selection::one(9), 3).is_none());
    }

    #[test]
    fn removing_all_clears_the_native_selection() {
        let selection = Selection::new(Some(900), 0..1024, 1024);
        let plan = Removal::from_selection(&selection, 1024).unwrap();
        assert_eq!(plan.selection(), Selection::default());
        assert!(Removal::from_selection(&selection, 0).is_none());
    }
}
