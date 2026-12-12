// Rust port of the folding and line visibility of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, WrapScope};
use crate::sci::per_line::{level_is_header, level_is_whitespace, level_number_part, FOLD_LEVEL_BASE};
use crate::sci::scintilla_types::{AutomaticFold, FoldAction, VisiblePolicy};
use crate::sci::{Line, Position};

impl Editor {
    /// Recursively expand a fold, making lines visible except where they have an unexpanded parent.
    pub fn expand_line(&self, line: Line) -> Line {
        let line_max_subord = self.doc().get_last_child(line, None, -1);
        let mut line = line + 1;
        let mut line_start = line;
        while line <= line_max_subord {
            if level_is_header(self.doc().get_fold_level(line)) {
                self.model_mut().pcs.set_visible(line_start, line, true);
                let expanded = self.model().pcs.expanded(line);
                line = if expanded { self.expand_line(line) } else { self.doc().get_last_child(line, None, -1) };
                line_start = line + 1;
            }
            line += 1;
        }
        if line_start <= line_max_subord {
            self.model_mut().pcs.set_visible(line_start, line_max_subord, true);
        }
        line_max_subord
    }

    pub fn set_fold_expanded(&self, line_doc: Line, expanded: bool) {
        let changed = self.model_mut().pcs.set_expanded(line_doc, expanded);
        if changed {
            self.redraw_sel_margin();
        }
    }

    pub fn fold_line(&self, mut line: Line, mut action: FoldAction) {
        if line < 0 {
            return;
        }
        if action == FoldAction::Toggle {
            if !level_is_header(self.doc().get_fold_level(line)) {
                line = self.doc().get_fold_parent(line);
                if line < 0 {
                    return;
                }
            }
            action = if self.model().pcs.expanded(line) { FoldAction::Contract } else { FoldAction::Expand };
        }

        if action == FoldAction::Contract {
            let line_max_subord = self.doc().get_last_child(line, None, -1);
            if line_max_subord > line {
                {
                    let pcs = &mut self.model_mut().pcs;
                    pcs.set_expanded(line, false);
                    pcs.set_visible(line + 1, line_max_subord, false);
                }
                let line_current = self.line_of(self.current_position());
                if line_current > line && line_current <= line_max_subord {
                    // This does not re-expand the fold
                    self.ensure_caret_visible();
                }
            }
        } else {
            if !self.model().pcs.visible(line) {
                self.ensure_line_visible(line, false);
                self.go_to_line(line);
            }
            self.model_mut().pcs.set_expanded(line, true);
            self.expand_line(line);
        }

        self.set_scroll_bars();
        self.redraw();
    }

    pub fn fold_expand(&self, line: Line, action: FoldAction, level: i32) {
        let mut expanding = action == FoldAction::Expand;
        if action == FoldAction::Toggle {
            expanding = !self.model().pcs.expanded(line);
        }
        // Ensure child lines lexed and fold information extracted before
        // flipping the state.
        let level = Some(level_number_part(level));
        self.doc().get_last_child(line, level, -1);
        self.set_fold_expanded(line, expanding);
        if expanding && !self.model().pcs.hidden_lines() {
            // Nothing to do
            return;
        }
        let line_max_subord = self.doc().get_last_child(line, level, -1);
        self.model_mut().pcs.set_visible(line + 1, line_max_subord, expanding);
        for line in line + 1..=line_max_subord {
            if level_is_header(self.doc().get_fold_level(line)) {
                self.set_fold_expanded(line, expanding);
            }
        }
        self.set_scroll_bars();
        self.redraw();
    }

    pub fn contracted_fold_next(&self, line_start: Line) -> Line {
        let doc = self.doc();
        let pcs = &self.model().pcs;
        let mut line = line_start;
        while line < doc.lines_total() {
            if !pcs.expanded(line) && level_is_header(doc.get_fold_level(line)) {
                return line;
            }
            line = pcs.contracted_next(line + 1);
            if line < 0 {
                return -1;
            }
        }
        -1
    }

    /// Recurse up from this line to find any folds that prevent this line from being visible
    /// and unfold them all.
    pub fn ensure_line_visible(&self, line_doc: Line, enforce_policy: bool) {
        // In case in need of wrapping to ensure display_from_doc works.
        if line_doc >= self.wrap_pending.get().start && self.wrap_lines(WrapScope::All) {
            self.redraw();
        }

        if !self.model().pcs.visible(line_doc) {
            let doc = self.doc();
            // Back up to find a non-blank line
            let mut look_line = line_doc;
            let mut look_line_level = doc.get_fold_level(look_line);
            while look_line > 0 && level_is_whitespace(look_line_level) {
                look_line -= 1;
                look_line_level = doc.get_fold_level(look_line);
            }
            let mut line_parent = doc.get_fold_parent(look_line);
            if line_parent < 0 {
                // Backed up to a top level line, so try to find parent of initial line
                line_parent = doc.get_fold_parent(line_doc);
            }
            if line_parent >= 0 {
                if line_doc != line_parent {
                    self.ensure_line_visible(line_parent, enforce_policy);
                }
                if !self.model().pcs.expanded(line_parent) {
                    self.model_mut().pcs.set_expanded(line_parent, true);
                    self.expand_line(line_parent);
                }
            }
            self.set_scroll_bars();
            self.redraw();
        }
        if enforce_policy && let Some(top_line) = self.top_line_for_policy(line_doc) {
            self.set_top_line(top_line.clamp(0, self.max_scroll_pos()));
            self.set_vertical_scroll_pos();
            self.redraw();
        }
    }

    /// Where the visibility policy scrolls to for a line, if it does.
    fn top_line_for_policy(&self, line_doc: Line) -> Option<Line> {
        let line_display = self.model().pcs.display_from_doc(line_doc);
        let top_line = self.top_line.get();
        let lines_on_screen = self.lines_on_screen();
        let bottom_line = top_line + lines_on_screen - 1;
        let visible_policy = self.visible_policy.get();
        let strict = visible_policy.policy.has(VisiblePolicy::Strict);
        let slop = visible_policy.slop as Line;
        if visible_policy.policy.has(VisiblePolicy::Slop) {
            if top_line > line_display || (strict && top_line + slop > line_display) {
                Some(line_display - slop)
            } else if line_display > bottom_line || (strict && line_display > bottom_line - slop) {
                Some(line_display - lines_on_screen + 1 + slop)
            } else {
                None
            }
        } else {
            (top_line > line_display || line_display > bottom_line || strict).then(|| line_display - lines_on_screen / 2 + 1)
        }
    }

    pub fn fold_all(&self, action: FoldAction) {
        let max_line = self.doc().lines_total();
        let contract_all = action.has(FoldAction::ContractEveryLevel);
        let action = FoldAction(action.0 & !FoldAction::ContractEveryLevel.0);
        let mut expanding = action == FoldAction::Expand;
        if !expanding {
            let length = self.doc().length();
            self.doc().ensure_styled_to(length);
        }
        let mut line = 0;
        if action == FoldAction::Toggle {
            // Discover current state
            while line < max_line {
                if level_is_header(self.doc().get_fold_level(line)) {
                    expanding = !self.model().pcs.expanded(line);
                    break;
                }
                line += 1;
            }
        }
        if expanding {
            let pcs = &mut self.model_mut().pcs;
            pcs.set_visible(0, max_line - 1, true);
            pcs.expand_all();
        } else {
            while line < max_line {
                let level = self.doc().get_fold_level(line);
                if level_is_header(level) {
                    if FOLD_LEVEL_BASE == level_number_part(level) {
                        self.set_fold_expanded(line, false);
                        let line_max_subord = self.doc().get_last_child(line, None, -1);
                        if line_max_subord > line {
                            self.model_mut().pcs.set_visible(line + 1, line_max_subord, false);
                            if !contract_all {
                                line = line_max_subord;
                            }
                        }
                    } else if contract_all {
                        self.set_fold_expanded(line, false);
                    }
                }
                line += 1;
            }
        }
        self.set_scroll_bars();
        self.redraw();
    }

    pub fn fold_changed(&self, line: Line, level_now: i32, level_prev: i32) {
        if level_is_header(level_now) {
            if !level_is_header(level_prev) {
                // Adding a fold point.
                self.set_fold_expanded(line, true);
                self.fold_expand(line, FoldAction::Expand, level_prev);
            }
        } else if level_is_header(level_prev) {
            let prev_line = line - 1;
            let prev_line_level = self.doc().get_fold_level(prev_line);

            // Combining two blocks where the first block is collapsed (e.g. by deleting the line(s) which separate(s) the two blocks)
            if level_number_part(prev_line_level) == level_number_part(level_now) && !self.model().pcs.visible(prev_line) {
                self.fold_line(self.doc().get_fold_parent(prev_line), FoldAction::Expand);
            }

            if !self.model().pcs.expanded(line) {
                // Removing the fold from one that has been contracted so should expand
                // otherwise lines are left invisible with no way to make them visible
                self.set_fold_expanded(line, true);
                // Combining two blocks where the second one is collapsed (e.g. by adding characters in the line which separates the two blocks)
                self.fold_expand(line, FoldAction::Expand, level_prev);
            }
        }
        if level_is_whitespace(level_now) {
            return;
        }
        let (number_now, number_prev) = (level_number_part(level_now), level_number_part(level_prev));
        if number_prev > number_now && self.model().pcs.hidden_lines() {
            // See if should still be hidden
            let parent_line = self.doc().get_fold_parent(line);
            let show = {
                let pcs = &self.model().pcs;
                parent_line < 0 || (pcs.expanded(parent_line) && pcs.visible(parent_line))
            };
            if show {
                self.model_mut().pcs.set_visible(line, line, true);
                self.set_scroll_bars();
                self.redraw();
            }
        }

        // Combining two blocks where the first one is collapsed (e.g. by adding characters in the line which separates the two blocks)
        if number_prev < number_now && self.model().pcs.hidden_lines() {
            let parent_line = self.doc().get_fold_parent(line);
            let expand = {
                let pcs = &self.model().pcs;
                !pcs.expanded(parent_line) && pcs.visible(line)
            };
            if expand {
                self.fold_line(parent_line, FoldAction::Expand);
            }
        }
    }

    pub fn need_shown(&self, pos: Position, len: Position) {
        if self.fold_automatic.get().has(AutomaticFold::Show) {
            let line_start = self.line_of(pos);
            let line_end = self.line_of(pos + len);
            for line in line_start..=line_end {
                self.ensure_line_visible(line, false);
            }
        } else {
            self.notify_need_shown(pos, len);
        }
    }
}
