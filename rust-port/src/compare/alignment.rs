use std::{cell::Cell, collections::BTreeMap};

use similar::DiffOp;
use windows_sys::Win32::Foundation::HWND;

use super::{details::Details, last_line, leading, send};

const SCI_ANNOTATIONSETTEXT: u32 = 2540;
const SCI_ANNOTATIONGETTEXT: u32 = 2541;
const SCI_ANNOTATIONSETSTYLE: u32 = 2542;
const SCI_ANNOTATIONGETSTYLE: u32 = 2543;
const SCI_ANNOTATIONGETLINES: u32 = 2546;
const SCI_ANNOTATIONSETVISIBLE: u32 = 2548;
const SCI_ANNOTATIONGETVISIBLE: u32 = 2549;
const SCI_GETALLLINESVISIBLE: u32 = 2236;
const SCI_GETWRAPMODE: u32 = 2269;
const STYLE_DEFAULT: isize = 32;
const ANNOTATION_STANDARD: usize = 1;
const MAX_GAP_ROWS: usize = super::MAX_LINES;
const GAP_PREFIX: &[u8] = b"         ";

#[derive(Default)]
pub(super) struct Alignment {
    original_modes: [Option<usize>; 2],
    leading: [usize; 2],
    top: Cell<usize>,
    display_rows_align: bool,
}

impl Alignment {
    pub fn apply(details: &Details, editors: [HWND; 2]) -> Self {
        let mut alignment = Self {
            display_rows_align: true,
            ..Self::default()
        };
        let mut gaps = [BTreeMap::<usize, usize>::new(), BTreeMap::new()];
        for op in aligned_operations(details) {
            let [old, new] = [op.old_range(), op.new_range()];
            let (side, rows, length) = if old.len() < new.len() {
                (0, new.len() - old.len(), old.end)
            } else if new.len() < old.len() {
                (1, old.len() - new.len(), new.end)
            } else {
                continue;
            };
            // Annotations follow a document line. Prefix gaps use view padding.
            if length == 0 {
                alignment.leading[side] += rows;
            } else {
                *gaps[side].entry(length - 1).or_default() += rows;
            }
        }

        // Other tools can attach annotations to the same documents. Keep
        // those untouched, including annotations that are currently hidden.
        if editors.iter().zip(&gaps).any(|(&editor, gaps)| {
            (!gaps.is_empty() || send(editor, SCI_ANNOTATIONGETVISIBLE, 0, 0) != 0)
                && (0..=last_line(editor))
                    .any(|line| send(editor, SCI_ANNOTATIONGETLINES, line, 0) > 0)
        }) {
            alignment.display_rows_align = false;
            return alignment;
        }
        for (side, (editor, gaps)) in editors.into_iter().zip(gaps).enumerate() {
            if gaps.is_empty() {
                continue;
            }
            let mode = send(editor, SCI_ANNOTATIONGETVISIBLE, 0, 0).max(0) as usize;
            alignment.original_modes[side] = Some(mode);
            for (line, rows) in gaps {
                alignment.display_rows_align &= rows <= MAX_GAP_ROWS;
                let rows = rows.min(MAX_GAP_ROWS);
                let mut text = Vec::with_capacity(GAP_PREFIX.len() + 2 * rows - 1);
                text.extend_from_slice(GAP_PREFIX);
                for _ in 1..rows {
                    text.extend_from_slice(b"\n ");
                }
                text.push(0);
                send(editor, SCI_ANNOTATIONSETTEXT, line, text.as_ptr() as isize);
                send(editor, SCI_ANNOTATIONSETSTYLE, line, STYLE_DEFAULT);
            }
            send(editor, SCI_ANNOTATIONSETVISIBLE, ANNOTATION_STANDARD, 0);
        }
        leading::install(editors, alignment.leading);
        alignment
    }

    pub fn matching_display_row(
        &self,
        side: usize,
        row: usize,
        editors: [HWND; 2],
    ) -> Option<usize> {
        (self.display_rows_align
            && editors.iter().all(|&editor| {
                send(editor, SCI_GETALLLINESVISIBLE, 0, 0) != 0
                    && send(editor, SCI_GETWRAPMODE, 0, 0) == 0
            }))
        .then(|| {
            let row = row + self.leading[side].min(self.top.get());
            self.set_top(row, editors);
            row.saturating_sub(self.leading[1 - side])
        })
    }

    pub fn set_top(&self, row: usize, editors: [HWND; 2]) {
        let old = self.top.replace(row);
        leading::set_top(editors, row);
        if (0..2).any(|side| {
            self.leading[side].saturating_sub(old) != self.leading[side].saturating_sub(row)
        }) {
            leading::reflow(editors[0]);
        }
        for (side, editor) in editors.into_iter().enumerate() {
            let target = row.saturating_sub(self.leading[side]);
            if send(editor, 2152, 0, 0) != target as isize {
                send(editor, 2613, target, 0);
            }
        }
    }

    pub fn clear(&self, editors: [HWND; 2]) {
        for (editor, mode) in editors.into_iter().zip(self.original_modes) {
            leading::clear(editor);
            let Some(mode) = mode else { continue };
            // Line edits can relocate annotations, so find the blank rows by
            // their contents instead of trusting saved numeric line indices.
            for line in 0..=last_line(editor) {
                let rows = send(editor, SCI_ANNOTATIONGETLINES, line, 0);
                if rows <= 0
                    || rows as usize > MAX_GAP_ROWS
                    || send(editor, SCI_ANNOTATIONGETSTYLE, line, 0) != STYLE_DEFAULT
                {
                    continue;
                }
                let length = GAP_PREFIX.len() + 2 * (rows as usize - 1);
                if send(editor, SCI_ANNOTATIONGETTEXT, line, 0) == length as isize {
                    let mut text = vec![0; length + 1];
                    send(
                        editor,
                        SCI_ANNOTATIONGETTEXT,
                        line,
                        text.as_mut_ptr() as isize,
                    );
                    if text[..length]
                        .strip_prefix(GAP_PREFIX)
                        .is_some_and(|tail| tail.as_chunks::<2>().0.iter().all(|row| row == b"\n "))
                    {
                        send(editor, SCI_ANNOTATIONSETTEXT, line, 0);
                    }
                }
            }
            if send(editor, SCI_ANNOTATIONGETVISIBLE, 0, 0) == ANNOTATION_STANDARD as isize {
                send(editor, SCI_ANNOTATIONSETVISIBLE, mode, 0);
            }
        }
    }
}

fn aligned_operations(details: &Details) -> Vec<DiffOp> {
    let mut aligned = Vec::new();
    for op in &details.ops {
        let DiffOp::Replace {
            old_index,
            old_len,
            new_index,
            new_len,
        } = *op
        else {
            aligned.push(*op);
            continue;
        };
        let mut old = old_index;
        let mut new = new_index;
        while old < old_index + old_len || new < new_index + new_len {
            let has_old = old < old_index + old_len;
            let has_new = new < new_index + new_len;
            if has_old
                && has_new
                && details.modified[0].binary_search(&old).is_ok()
                && details.modified[1].binary_search(&new).is_ok()
            {
                aligned.push(DiffOp::Replace {
                    old_index: old,
                    old_len: 1,
                    new_index: new,
                    new_len: 1,
                });
            } else {
                if has_old {
                    aligned.push(DiffOp::Delete {
                        old_index: old,
                        old_len: 1,
                        new_index: new,
                    });
                }
                if has_new {
                    aligned.push(DiffOp::Insert {
                        old_index: old + usize::from(has_old),
                        new_index: new,
                        new_len: 1,
                    });
                }
            }
            old += usize::from(has_old);
            new += usize::from(has_new);
        }
    }
    aligned
}
