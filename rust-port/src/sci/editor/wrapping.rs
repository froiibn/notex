// Rust port of the line wrapping of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::{Editor, EditorResult, LineDocSub, WrapPending, WrapScope};
use crate::sci::document::UndoGroup;
use crate::sci::edit_view::{LayoutSource, Measurer, ModelView};
use crate::sci::elapsed_period::ElapsedPeriod;
use crate::sci::geometry::trunc_i32;
use crate::sci::position_cache::{LineLayout, SharedLineLayout, SignificantLines, ValidLevel};
use crate::sci::scintilla_types::{AnnotationVisible, Supports, Wrap};
use crate::sci::surface::Surface;
use crate::sci::{Line, Position};

/// Lines less than this are laid out in blocks in parallel.
/// Longer lines are multi-threaded inside `layout_line`.
/// This allows faster processing when lines differ greatly in length and thus time to lay out.
const LENGTH_TO_MULTI_THREAD: Position = 4000;

/// Generally, source code lines are mostly shorter than this so use it for initial `LineLayout` size.
const LENGTH_COMMON: i32 = 200;

/// Runs `f` on a layout, which must not be used by `f` in another way.
fn with_layout<R>(ll: &SharedLineLayout, f: impl FnOnce(&mut LineLayout) -> R) -> R {
    f(&mut ll.lock().unwrap_or_else(PoisonError::into_inner))
}

impl Editor {
    pub fn wrapping(&self) -> bool {
        self.vs().wrap.state != Wrap::None
    }

    /// `NeedWrapping` with its default arguments.
    pub fn need_wrapping_all(&self) {
        self.need_wrapping(0, WrapPending::LINE_LARGE);
    }

    pub fn need_wrapping(&self, doc_line_start: Line, doc_line_end: Line) {
        let mut pending = self.wrap_pending.get();
        let added = pending.add_range(doc_line_start, doc_line_end);
        self.wrap_pending.set(pending);
        if added {
            self.view_mut().llc.invalidate(ValidLevel::Positions);
        }
        // Wrap lines during idle.
        if self.wrapping() && self.wrap_pending.get().needs_wrap() {
            self.set_idle(true);
        }
    }

    /// Lays a line out at `width` and returns its layout and number of display lines.
    pub(super) fn lay_out_line(&self, surface: &mut dyn Surface, line: Line, width: i32) -> (SharedLineLayout, i32) {
        let model = self.model();
        let mut view = self.view_mut();
        let ll = view.retrieve_line_layout(line, &ModelView::new(&model, self));
        let lines = with_layout(&ll, |ll| {
            view.layout_line(&model, surface, &self.vs(), ll, width);
            ll.lines
        });
        (ll, lines)
    }

    fn annotation_lines(&self, line: Line) -> i32 {
        if self.vs().annotation_visible == AnnotationVisible::Hidden { 0 } else { self.doc().annotation_lines(line) }
    }

    /// Whether the height of the line changed.
    pub fn wrap_one_line(&self, surface: &mut dyn Surface, line_to_wrap: Line) -> bool {
        let wrap_width = self.model().wrap_width;
        let (_, lines) = self.lay_out_line(surface, line_to_wrap, wrap_width);
        let height = lines + self.annotation_lines(line_to_wrap);
        self.model_mut().pcs.set_height(line_to_wrap, height)
    }

    /// Wraps the short lines of a block, on several threads if there are several, and
    /// returns how many display lines each takes: 0 for those left because they are long.
    fn wrap_short_lines(&self, surface: &mut dyn Surface, line_to_wrap: Line, lines_being_wrapped: usize, threads: usize, significant: &SignificantLines) -> Vec<i32> {
        let model = self.model();
        let model_view = ModelView::new(&model, self);
        let vs = self.vs();
        let doc = model.pdoc();
        let wrap_width = model.wrap_width;
        let line_at = |i: usize| line_to_wrap + i as Line;
        let short = |line: Line| doc.line_length(line) < LENGTH_TO_MULTI_THREAD;

        if threads > 1
            && let Some(measure) = surface.thread_safe_measure()
        {
            // The line layout cache can not be accessed from multiple threads
            // simultaneously, so take what they need from it first.
            let mut view = self.view_mut();
            let cached: Vec<Option<SharedLineLayout>> = (0..lines_being_wrapped)
                .map(line_at)
                .map(|line| (short(line) && significant.line_may_cache(line)).then(|| view.retrieve_line_layout(line, &model_view)))
                .collect();
            let lines_after_wrap: Vec<AtomicI32> = (0..lines_being_wrapped).map(|_| AtomicI32::new(0)).collect();
            let next_index = AtomicUsize::new(0);
            let layouter = view.line_layouter();
            let source = LayoutSource::new(&model);
            let vs = &*vs;
            let wrap = || {
                // Reused for non-significant lines, avoiding allocation costs.
                let mut temporary = LineLayout::new(-1, LENGTH_COMMON);
                loop {
                    let i = next_index.fetch_add(1, Ordering::AcqRel);
                    let Some(lines) = lines_after_wrap.get(i) else {
                        break;
                    };
                    let line = line_to_wrap + i as Line;
                    let length_line = source.line_length(line);
                    if length_line >= LENGTH_TO_MULTI_THREAD {
                        continue;
                    }
                    let lay_out = |ll: &mut LineLayout| {
                        layouter.layout_line(source, Measurer::Shared(measure), vs, ll, wrap_width);
                        ll.lines
                    };
                    let count = match &cached[i] {
                        Some(ll) => with_layout(ll, lay_out),
                        None => {
                            temporary.re_set(line, length_line);
                            lay_out(&mut temporary)
                        }
                    };
                    lines.store(count, Ordering::Release);
                }
            };
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(&wrap);
                }
            });
            return lines_after_wrap.into_iter().map(AtomicI32::into_inner).collect();
        }

        let temporary: SharedLineLayout = Arc::new(Mutex::new(LineLayout::new(-1, LENGTH_COMMON)));
        (0..lines_being_wrapped).map(line_at).map(|line| if short(line) { self.wrap_line_of_block(surface, line, &temporary, significant, &model_view) } else { 0 }).collect()
    }

    /// Lays out one line of a block on this thread and returns its number of display lines.
    fn wrap_line_of_block(&self, surface: &mut dyn Surface, line: Line, temporary: &SharedLineLayout, significant: &SignificantLines, model: &ModelView<'_>) -> i32 {
        let mut view = self.view_mut();
        let cached = significant.line_may_cache(line).then(|| view.retrieve_line_layout(line, model));
        let ll = cached.as_ref().unwrap_or(temporary);
        with_layout(ll, |ll| {
            if cached.is_none() {
                ll.re_set(line, model.pdoc().line_length(line));
            }
            view.layout_line(model, surface, &self.vs(), ll, model.wrap_width);
            ll.lines
        })
    }

    /// Returns true if the height of a line changed.
    fn wrap_block(&self, surface: &mut dyn Surface, line_to_wrap: Line, line_to_wrap_end: Line) -> bool {
        let lines_being_wrapped = (line_to_wrap_end - line_to_wrap) as usize;

        let mut threads = lines_being_wrapped.min(self.view().get_layout_threads() as usize);
        if surface.supports_feature(Supports::ThreadSafeMeasureWidths) == 0 {
            threads = 1;
        }

        let mut ep_wrapping = ElapsedPeriod::new();

        // Wrap all the short lines in multiple threads

        // Lines that are less likely to be re-examined should not be read from or written to the cache.
        let significant = SignificantLines {
            line_caret: self.line_of(self.current_position()),
            line_top: self.model().pcs.doc_from_display(self.top_line.get()),
            lines_on_screen: self.lines_on_screen() + 1,
            level: self.view().llc.get_level(),
        };

        let mut lines_after_wrap = self.wrap_short_lines(surface, line_to_wrap, lines_being_wrapped, threads, &significant);

        // Multiply duration by number of threads to produce (near) equivalence to duration if single threaded
        let duration_short_lines = ep_wrapping.restart();
        let duration_short_lines_threads = duration_short_lines * threads as f64;

        // Wrap all the long lines in the main thread.
        // layout_line may then multi-thread over segments in each line.
        let large: SharedLineLayout = Arc::new(Mutex::new(LineLayout::new(-1, LENGTH_COMMON)));
        for (i, lines) in lines_after_wrap.iter_mut().enumerate().filter(|(_, lines)| **lines == 0) {
            let model = self.model();
            *lines = self.wrap_line_of_block(surface, line_to_wrap + i as Line, &large, &significant, &ModelView::new(&model, self));
        }

        let duration_long_lines = ep_wrapping.duration();
        let doc = self.doc();
        let bytes_being_wrapped = (doc.line_start(line_to_wrap_end) - doc.line_start(line_to_wrap)) as usize;

        let mut changed = false;
        let mut pending = self.wrap_pending.get();
        for (line, lines) in (line_to_wrap..line_to_wrap_end).zip(lines_after_wrap) {
            let height = lines + self.annotation_lines(line);
            changed |= self.model_mut().pcs.set_height(line, height);
            pending.wrapped(line);
        }
        self.wrap_pending.set(pending);

        let mut duration = self.duration_wrap_one_byte.get();
        duration.add_sample(bytes_being_wrapped, duration_short_lines_threads + duration_long_lines);
        self.duration_wrap_one_byte.set(duration);

        changed
    }

    /// Perform wrapping for a subset of the lines needing wrapping.
    /// Returns true if wrapping occurred.
    pub fn wrap_lines(&self, scope: WrapScope) -> bool {
        let mut good_top_line = self.top_line.get();
        let mut wrap_occurred = false;
        if !self.wrapping() {
            if self.model().wrap_width != LineLayout::WRAP_WIDTH_INFINITE {
                self.model_mut().wrap_width = LineLayout::WRAP_WIDTH_INFINITE;
                for line_doc in 0..self.doc().lines_total() {
                    let height = 1 + self.annotation_lines(line_doc);
                    self.model_mut().pcs.set_height(line_doc, height);
                }
                wrap_occurred = true;
            }
            self.wrap_pending.set(WrapPending::default());
        } else if self.wrap_pending.get().needs_wrap() {
            match self.wrap_pending_lines(scope) {
                None => return false,
                Some((occurred, top_line)) => {
                    wrap_occurred = occurred;
                    good_top_line = top_line.unwrap_or(good_top_line);
                }
            }
        }

        if wrap_occurred {
            self.inside_wrap_scroll.set(true);
            self.set_scroll_bars();
            self.set_top_line(good_top_line.clamp(0, self.max_scroll_pos()));
            self.set_vertical_scroll_pos();
            self.inside_wrap_scroll.set(false);
        }

        wrap_occurred
    }

    /// The part of `wrap_lines` for pending lines: whether a height changed, and the top
    /// line that shows the same text as before. `None` when the scope needs no wrapping.
    fn wrap_pending_lines(&self, mut scope: WrapScope) -> Option<(bool, Option<Line>)> {
        let doc = self.doc();
        self.wrap_pending.update(|mut pending| {
            pending.start = pending.start.min(doc.lines_total());
            pending
        });
        if !self.set_idle(true) {
            // Idle processing not supported so full wrap required.
            scope = WrapScope::All;
        }
        let doc = self.doc();
        let pending = self.wrap_pending.get();
        // Decide where to start wrapping
        let mut line_to_wrap = pending.start;
        let mut line_to_wrap_end = pending.end.min(doc.lines_total());

        let top_line = self.top_line.get();
        let (line_doc_top, sub_line_top) = {
            let pcs = &self.model().pcs;
            let line_doc_top = pcs.doc_from_display(top_line);
            (line_doc_top, top_line - pcs.display_from_doc(line_doc_top))
        };
        let line_scroll_to = self.scroll_to_after_wrap.get().unwrap_or(LineDocSub { line_doc: line_doc_top, sub_line: sub_line_top });
        let actions_in = |seconds_allowed: f64, least: Line, most: Line| (self.duration_wrap_one_byte.get().actions_in_allowed_time(seconds_allowed) as Line).clamp(least, most);
        match scope {
            WrapScope::Visible => {
                line_to_wrap = cpp_clamp_line(line_doc_top - 5, pending.start, doc.lines_total());
                // Priority wrap to just after visible area.
                // Since wrapping could reduce display lines, treat each
                // as taking only one display line.
                line_to_wrap_end = line_doc_top;
                let mut lines = self.lines_on_screen() + 1;
                let line_last = doc.line_from_position_after(line_to_wrap, actions_in(0.1, 0x2000, 0x20_0000));
                let model = self.model();
                let max_line = line_last.min(model.pcs.lines_in_doc());
                while line_to_wrap_end < max_line && lines > 0 {
                    if model.pcs.visible(line_to_wrap_end) {
                        lines -= 1;
                    }
                    line_to_wrap_end += 1;
                }
                // .. and if the paint window is outside pending wraps
                if line_to_wrap > pending.end || line_to_wrap_end < pending.start {
                    // Currently visible text does not need wrapping
                    return None;
                }
            }
            WrapScope::Idle => {
                // Try to keep time taken by wrapping reasonable so interaction remains smooth.
                line_to_wrap_end = doc.line_from_position_after(line_to_wrap, actions_in(0.01, 0x200, 0x2_0000));
            }
            WrapScope::All => {}
        }
        let line_end_need_wrap = pending.end.min(doc.lines_total());
        line_to_wrap_end = line_to_wrap_end.min(line_end_need_wrap);

        // Ensure all lines being wrapped are styled.
        let pos_end = doc.line_start(line_to_wrap_end);
        self.doc().ensure_styled_to(pos_end);

        let mut wrap_occurred = false;
        let mut good_top_line = None;
        if line_to_wrap < line_to_wrap_end {
            let width = trunc_i32(self.text_area_rectangle().width());
            self.model_mut().wrap_width = width;
            self.refresh_style_data();
            if let Some(mut surface) = self.create_measurement_surface() {
                wrap_occurred = self.wrap_block(&mut *surface, line_to_wrap, line_to_wrap_end);

                good_top_line = Some(self.model().pcs.display_from_doc_sub(line_scroll_to.line_doc, line_scroll_to.sub_line));
            }
        }

        // If wrapping is done, bring it to resting position
        if self.wrap_pending.get().start >= line_end_need_wrap {
            self.wrap_pending.set(WrapPending::default());
            self.scroll_to_after_wrap.set(None);
        }
        Some((wrap_occurred, good_top_line))
    }

    /// The client area between the margins and the right margin.
    pub(super) fn text_area_rectangle(&self) -> crate::sci::geometry::PRectangle {
        let mut rc_text_area = self.get_client_rectangle();
        let vs = self.vs();
        rc_text_area.left = f64::from(vs.text_start);
        rc_text_area.right -= f64::from(vs.right_margin_width);
        rc_text_area
    }

    pub fn wrap_count(&self, line: Line) -> i32 {
        let wrap_width = self.model().wrap_width;
        match self.create_measurement_surface() {
            Some(mut surface) => self.lay_out_line(&mut *surface, line, wrap_width).1,
            None => 1,
        }
    }

    fn extend_target(&self, length: Position) {
        self.target_range.update(|mut target_range| {
            target_range.end.add(length);
            target_range
        });
    }

    fn target_contains_protected(&self) -> bool {
        let target_range = self.target_range.get();
        self.range_contains_protected(target_range.start.position(), target_range.end.position())
    }

    pub fn lines_join(&self) -> EditorResult {
        if self.target_contains_protected() {
            return Ok(());
        }
        let mut doc = self.doc();
        let _ug = UndoGroup::new(self.doc(), true);
        let line = doc.sci_line_from_position(self.target_range.get().start.position());
        let mut pos = doc.line_end(line);
        while pos < self.target_range.get().end.position() {
            let ch_prev = doc.char_at(pos - 1);
            let width_char = doc.len_char(pos) as Position;
            self.extend_target(-width_char);
            doc.delete_chars(pos, width_char);
            if ch_prev != b' ' {
                // Ensure at least one space separating previous lines
                let length_inserted = doc.insert_string(pos, b" ")?;
                self.extend_target(length_inserted);
            }
            pos = doc.line_end(line);
        }
        Ok(())
    }

    pub fn lines_split(&self, pixel_width: i32) -> EditorResult {
        if self.target_contains_protected() {
            return Ok(());
        }
        let pixel_width = if pixel_width == 0 { trunc_i32(self.get_text_rectangle().width()) } else { pixel_width };
        let mut doc = self.doc();
        let target_range = self.target_range.get();
        let line_start = doc.sci_line_from_position(target_range.start.position());
        let mut line_end = doc.sci_line_from_position(target_range.end.position());
        let eol = doc.eol_string();
        let _ug = UndoGroup::new(self.doc(), true);
        let mut line = line_start;
        while line <= line_end {
            if let Some(mut surface) = self.create_measurement_surface() {
                let pos_line_start = doc.line_start(line);
                // When line ends are shown and wider than the width, the original splits them
                // off one after the other for ever
                let only_line_end = doc.line_end_position(line) == pos_line_start;
                let (ll, _) = self.lay_out_line(&mut *surface, line, pixel_width);
                let mut length_inserted_total = 0;
                let mut sub_line = 1;
                // The layout is in the cache, where inserting text can bring it up to date
                while !only_line_end
                    && let Some(start) = with_layout(&ll, |ll| (sub_line < ll.lines).then(|| ll.line_start(sub_line)))
                {
                    let length_inserted = doc.insert_string(pos_line_start + length_inserted_total + start as Position, eol)?;
                    self.extend_target(length_inserted);
                    length_inserted_total += length_inserted;
                    sub_line += 1;
                }
            }
            line_end = doc.sci_line_from_position(self.target_range.get().end.position());
            line += 1;
        }
        Ok(())
    }
}

/// `std::clamp`, whose limits a message sent by the host may have put in the wrong order.
fn cpp_clamp_line(value: Line, low: Line, high: Line) -> Line {
    if value < low {
        low
    } else if high < value {
        high
    } else {
        value
    }
}
