// Oracle for the Rust port of Scintilla's editor model (rust-port/src/sci/selection.rs,
// key_map.rs, case_convert.rs, edit_model.rs): the original Selection.cxx, KeyMap.cxx,
// EditModel.cxx, ContractionState.cxx and UniqueString.cxx compiled unchanged from the
// pinned upstream sources into the document oracle archive (which already holds
// Document.cxx and CaseConvert.cxx). The build defines Scintilla as NotexDocumentOracle
// so none of these symbols meet the product's adapted copies.
// tests/sci_edit_model_oracle_reference.rs drives the same operations on these and on
// the Rust ports and compares every result.

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <cassert>
#include <climits>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <map>
#include <set>
#include <forward_list>
#include <optional>
#include <algorithm>
#include <memory>
#include <charconv>
#include <system_error>

#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ILoader.h"
#include "ILexer.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/CharacterCategoryMap.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/UniqueString.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/ContractionState.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/KeyMap.h"
#include "scintilla/src/Indicator.h"
#include "scintilla/src/LineMarker.h"
#include "scintilla/src/Style.h"
#include "scintilla/src/ViewStyle.h"
#include "scintilla/src/CharClassify.h"
#include "scintilla/src/Decoration.h"
#include "scintilla/src/CaseFolder.h"
#include "scintilla/src/CaseConvert.h"
#include "scintilla/src/Document.h"
#include "scintilla/src/UniConversion.h"
#include "scintilla/src/Selection.h"
#include "scintilla/src/PositionCache.h"
#include "scintilla/src/EditModel.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

namespace {

// ---- Selection ----

void PushPosition(std::vector<int64_t> &values, SelectionPosition sp) {
	values.push_back(sp.Position());
	values.push_back(sp.VirtualSpace());
}

void PushRange(std::vector<int64_t> &values, const SelectionRange &range) {
	PushPosition(values, range.caret);
	PushPosition(values, range.anchor);
}

void PushSegment(std::vector<int64_t> &values, const SelectionSegment &segment) {
	PushPosition(values, segment.start);
	PushPosition(values, segment.end);
}

void PushString(std::vector<int64_t> &values, const std::string &text) {
	values.push_back(static_cast<int64_t>(text.length()));
	for (const char ch : text)
		values.push_back(static_cast<unsigned char>(ch));
}

// Positions are built through the public constructors, which clamp negative virtual
// space, exactly as tests/sci_edit_model_oracle_reference.rs builds them.
SelectionPosition Sp(const int64_t *a) {
	return SelectionPosition(a[0], a[1]);
}

SelectionRange Sr(const int64_t *a) {
	return SelectionRange(Sp(a), Sp(a + 2));
}

void SnapshotSelection(std::vector<int64_t> &values, const Selection &sel) {
	values.push_back(static_cast<int64_t>(sel.selType));
	values.push_back(static_cast<int64_t>(sel.Count()));
	values.push_back(static_cast<int64_t>(sel.Main()));
	values.push_back(sel.MoveExtends());
	values.push_back(sel.Tentative());
	values.push_back(sel.IsRectangular());
	PushRange(values, sel.RectangularCopy());
	for (size_t r = 0; r < sel.Count(); r++)
		PushRange(values, sel.Range(r));
	values.push_back(sel.MainCaret());
	values.push_back(sel.MainAnchor());
	PushSegment(values, sel.Limits());
	PushSegment(values, sel.LimitsForRectangularElseMain());
	PushPosition(values, sel.Start());
	values.push_back(sel.Empty());
	PushPosition(values, sel.Last());
	values.push_back(sel.Length());
	PushString(values, sel.ToString());
}

// Classifies a serialized selection before it reaches Selection(std::string_view), with
// the same public pieces the constructor uses. 0: the constructor is defined for it.
// 1: the original ends with no range (or calls Clear on an empty range vector), so its
// next use reads past the vector. 2: a rectangular form whose main index needs more
// ranges than this test allocates.
int SerializedGuard(std::string_view sv) {
	if (sv.empty())
		return 1;
	bool rectangular = false;
	switch (sv.front()) {
	case 'R':
	case 'T':
		rectangular = true;
		sv.remove_prefix(1);
		break;
	case 'L':
		sv.remove_prefix(1);
		break;
	default:
		break;
	}
	size_t mainRange = 0;
	if (!sv.empty() && sv.front() == '#') {
		sv.remove_prefix(1);
		const std::from_chars_result res = std::from_chars(sv.data(), sv.data() + sv.size(), mainRange);
		if (res.ec != std::errc{})
			return 1;
		sv.remove_prefix(res.ptr - sv.data());
		if (!sv.empty() && sv.front() == ',')
			sv.remove_prefix(1);
	}
	try {
		if (rectangular) {
			const SelectionRange range(sv);
			return mainRange > 100000 ? 2 : 0;
		}
		if (sv.empty())
			return 1;
		if (sv.front() == ',')
			sv.remove_prefix(1);
		const SelectionRange range(sv);
	} catch (const std::runtime_error &) {
		return 1;
	}
	return 0;
}

struct SelectionOracle {
	Selection sel;
	std::vector<int64_t> values;

	int64_t Op(int op, const int64_t *a, const char *text, size_t textLength) {
		switch (op) {
		case 0: SnapshotSelection(values, sel); return 0;
		case 1: sel.SetSelection(Sr(a)); return 0;
		case 2: sel.AddSelection(Sr(a)); return 0;
		case 3: sel.AddSelectionWithoutTrim(Sr(a)); return 0;
		case 4: sel.DropSelection(static_cast<size_t>(a[0])); return 0;
		case 5: sel.DropAdditionalRanges(); return 0;
		case 6: sel.TentativeSelection(Sr(a)); return 0;
		case 7: sel.CommitTentative(); return 0;
		case 8: sel.RotateMain(); return 0;
		case 9: sel.SetMain(static_cast<size_t>(a[0])); return 0;
		case 10: sel.MovePositions(a[0] != 0, a[1], a[2]); return 0;
		case 11: sel.TrimSelection(Sr(a)); return 0;
		case 12: sel.TrimOtherSelections(static_cast<size_t>(a[4]), Sr(a)); return 0;
		case 13: sel.Clear(); return 0;
		case 14: sel.RemoveDuplicates(); return 0;
		case 15: sel.Truncate(a[0]); return 0;
		case 16: sel.SetMoveExtends(a[0] != 0); return 0;
		case 17: sel.selType = static_cast<Selection::SelTypes>(a[0]); return 0;
		case 18: sel.Rectangular() = Sr(a); return 0;
		case 19: sel.Range(static_cast<size_t>(a[4])) = Sr(a); return 0;
		case 20: return static_cast<int64_t>(sel.CharacterInSelection(a[0]));
		case 21: return static_cast<int64_t>(sel.InSelectionForEOL(a[0]));
		case 22: return sel.VirtualSpaceFor(a[0]);
		case 23: return static_cast<int64_t>(sel.RangeType(static_cast<size_t>(a[0])));
		case 24: {
			const std::string_view sv(text, textLength);
			const int guard = SerializedGuard(sv);
			if (guard == 0)
				sel = Selection(sv);
			return guard;
		}
		case 25: {
			std::vector<SelectionRange> ranges = sel.RangesCopy();
			std::reverse(ranges.begin(), ranges.end());
			sel.SetRanges(ranges);
			return 0;
		}
		case 26: {
			// Range on its own: a[0..4] the range, a[4..8] another range, a[8] a position,
			// a[9] a length, a[10] a flag.
			const SelectionRange other = Sr(a + 4);
			const SelectionPosition sp = Sp(a + 4);
			SelectionRange r = Sr(a);
			values.push_back(r.Empty());
			values.push_back(r.Length());
			values.push_back(r.Contains(a[8]));
			values.push_back(r.Contains(sp));
			values.push_back(r.ContainsCharacter(a[8]));
			values.push_back(r.ContainsCharacter(sp));
			PushSegment(values, r.Intersect(other.AsSegment()));
			PushSegment(values, r.AsSegment());
			PushPosition(values, r.Start());
			PushPosition(values, r.End());
			values.push_back(r == other);
			values.push_back(r < other);
			PushString(values, r.ToString());
			SelectionRange started = r;
			started.StartSet(sp);
			PushRange(values, started);
			SelectionRange ended = r;
			ended.EndSet(sp);
			PushRange(values, ended);
			SelectionRange trimmed = r;
			values.push_back(trimmed.Trim(other));
			PushRange(values, trimmed);
			SelectionRange moved = r;
			moved.MoveForInsertDelete(a[10] != 0, a[8], a[9]);
			PushRange(values, moved);
			SelectionRange truncated = r;
			truncated.Truncate(a[9]);
			PushRange(values, truncated);
			SelectionRange minimized = r;
			minimized.MinimizeVirtualSpace();
			PushRange(values, minimized);
			SelectionRange backed = r;
			values.push_back(backed.BackSpaceVirtual());
			PushRange(values, backed);
			SelectionRange swapped = r;
			swapped.Swap();
			PushRange(values, swapped);
			SelectionRange cleared = r;
			cleared.ClearVirtualSpace();
			PushRange(values, cleared);
			return 0;
		}
		case 27: {
			// Position on its own: a[0..2] the position, a[2..4] another, a[4] a flag,
			// a[5] a start, a[6] a length, a[7] a flag, a[8] an increment.
			const SelectionPosition p = Sp(a);
			const SelectionPosition q = Sp(a + 2);
			values.push_back(p < q);
			values.push_back(p > q);
			values.push_back(p <= q);
			values.push_back(p >= q);
			values.push_back(p == q);
			values.push_back(p != q);
			values.push_back(p.IsValid());
			PushString(values, p.ToString());
			SelectionPosition moved = p;
			moved.MoveForInsertDelete(a[4] != 0, a[5], a[6], a[7] != 0);
			PushPosition(values, moved);
			SelectionPosition added = p;
			added.Add(a[8]);
			added.AddVirtualSpace(a[6]);
			PushPosition(values, added);
			SelectionPosition virtualSet = p;
			virtualSet.SetVirtualSpace(a[8]);
			PushPosition(values, virtualSet);
			SelectionSegment segment(p, q);
			PushSegment(values, segment);
			values.push_back(segment.Empty());
			values.push_back(segment.Length());
			segment.Extend(SelectionPosition(a[5], a[6]));
			PushSegment(values, segment);
			PushSegment(values, segment.Subtract(a[8]));
			return 0;
		}
		default:
			break;
		}
		throw std::invalid_argument("unknown operation");
	}
};

// ---- EditModel ----

struct TestModel final : EditModel {
	Sci::Line TopLineOfMain() const noexcept override {
		return 0;
	}
	Point GetVisibleOriginInMain() const override {
		return Point();
	}
	Sci::Line LinesOnScreen() const override {
		return 0;
	}
};

struct OtherViewState final : ViewState {
	void TruncateUndo(int) override {}
};

Sci::Position MovePositionForInsertion(Sci::Position position, Sci::Position startInsertion, Sci::Position length) noexcept {
	if (position > startInsertion) {
		return position + length;
	}
	return position;
}

Sci::Position MovePositionForDeletion(Sci::Position position, Sci::Position startDeletion, Sci::Position length) noexcept {
	if (position > startDeletion) {
		const Sci::Position endDeletion = startDeletion + length;
		if (position > endDeletion) {
			return position - length;
		}
		return startDeletion;
	}
	return position;
}

// The model-related part of Editor::NotifyModified, with the selection history
// remembered only into an existing model state (the driver ensures it beforehand).
// tests/sci_edit_model_oracle_reference.rs has the same watcher.
struct ModelWatcher final : DocWatcher {
	EditModel *model;
	Sci::Line topLine = 0;
	explicit ModelWatcher(EditModel *model_) noexcept : model(model_) {}
	void NotifyModifyAttempt(Document *, void *) override {}
	void NotifySavePoint(Document *, void *, bool) override {}
	void NotifyModified(Document *doc, DocModification mh, void *) override {
		EditModel &m = *model;
		if (FlagSet(m.undoSelectionHistoryOption, UndoSelectionHistoryOption::Enabled) &&
			FlagSet(mh.modificationType, ModificationFlags::User) && m.modelState) {
			if (FlagSet(mh.modificationType, ModificationFlags::BeforeInsert | ModificationFlags::BeforeDelete)) {
				m.modelState->RememberSelectionForUndo(doc->UndoCurrent(), m.sel);
				m.needRedoRemembered = true;
			}
			if (FlagSet(mh.modificationType, ModificationFlags::InsertText | ModificationFlags::DeleteText)) {
				if (!doc->AfterUndoSequenceStart())
					m.modelState->RememberSelectionOntoStack(doc->UndoCurrent(), topLine);
			}
		}
		if (FlagSet(mh.modificationType, ModificationFlags::InsertText)) {
			m.sel.MovePositions(true, mh.position, mh.length);
			m.braces[0] = MovePositionForInsertion(m.braces[0], mh.position, mh.length);
			m.braces[1] = MovePositionForInsertion(m.braces[1], mh.position, mh.length);
		} else if (FlagSet(mh.modificationType, ModificationFlags::DeleteText)) {
			m.sel.MovePositions(false, mh.position, mh.length);
			m.braces[0] = MovePositionForDeletion(m.braces[0], mh.position, mh.length);
			m.braces[1] = MovePositionForDeletion(m.braces[1], mh.position, mh.length);
		}
		if (mh.linesAdded != 0) {
			Sci::Line lineOfPos = doc->SciLineFromPosition(mh.position);
			if (mh.position > doc->LineStart(lineOfPos))
				lineOfPos++;	// Affecting subsequent lines
			if (mh.linesAdded > 0) {
				m.pcs->InsertLines(lineOfPos, mh.linesAdded);
			} else {
				m.pcs->DeleteLines(lineOfPos, -mh.linesAdded);
			}
		}
	}
	void NotifyDeleted(Document *, void *) noexcept override {}
	void NotifyStyleNeeded(Document *, void *, Sci::Position) override {}
	void NotifyErrorOccurred(Document *, void *, Status) override {}
	void NotifyGroupCompleted(Document *, void *) noexcept override {}
};

void PushText(std::vector<int64_t> &values, const char *text) {
	if (!text) {
		values.push_back(-1);
		return;
	}
	PushString(values, text);
}

void PushHistory(std::vector<int64_t> &values, const SelectionHistory &history) {
	values.push_back(history.indexCurrent);
	PushString(values, history.ssCurrent);
	values.push_back(static_cast<int64_t>(history.stack.size()));
	for (const auto &[index, entry] : history.stack) {
		values.push_back(index);
		PushString(values, entry.selection);
		values.push_back(entry.topLine);
	}
}

struct ModelOracle {
	TestModel model;
	ModelWatcher watcher;
	std::vector<int64_t> values;

	ModelOracle() : watcher(&model) {
		model.pdoc->AddWatcher(&watcher, nullptr);
	}
	~ModelOracle() {
		model.pdoc->RemoveWatcher(&watcher, nullptr);
	}

	void Snapshot() {
		EditModel &m = model;
		Document &d = *m.pdoc;
		values.push_back(m.inOverstrike);
		values.push_back(m.xOffset);
		values.push_back(m.trackLineWidth);
		// reprs belongs to the view half of stage 4 and is not compared.
		values.push_back(m.caret.active);
		values.push_back(m.caret.on);
		values.push_back(m.caret.period);
		PushPosition(values, m.posDrag);
		values.push_back(m.braces[0]);
		values.push_back(m.braces[1]);
		values.push_back(m.bracesMatchStyle);
		values.push_back(m.highlightGuideColumn);
		values.push_back(m.hasFocus);
		values.push_back(m.primarySelection);
		PushString(values, m.copySeparator);
		values.push_back(static_cast<int64_t>(m.imeInteraction));
		values.push_back(static_cast<int64_t>(m.bidirectional));
		values.push_back(static_cast<int64_t>(m.foldFlags));
		values.push_back(static_cast<int64_t>(m.foldDisplayTextStyle));
		values.push_back(m.hotspot.First());
		values.push_back(m.hotspot.Last());
		values.push_back(m.hotspotSingleLine);
		values.push_back(m.hoverIndicatorPos);
		values.push_back(static_cast<int64_t>(m.changeHistoryOption));
		values.push_back(m.wrapWidth);
		values.push_back(static_cast<int64_t>(m.undoSelectionHistoryOption));
		values.push_back(m.needRedoRemembered);
		values.push_back(m.BidirectionalEnabled());
		values.push_back(m.BidirectionalR2L());
		const SurfaceMode mode = m.CurrentSurfaceMode();
		values.push_back(mode.codePage);
		values.push_back(mode.bidiR2L);
		PushText(values, m.GetDefaultFoldDisplayText());
		SnapshotSelection(values, m.sel);
		const Sci::Line lines = d.LinesTotal();
		values.push_back(d.Length());
		values.push_back(lines);
		values.push_back(d.UndoCurrent());
		values.push_back(m.pcs->LinesInDoc());
		values.push_back(m.pcs->LinesDisplayed());
		for (Sci::Line line = 0; line < lines; line++) {
			values.push_back(m.pcs->GetExpanded(line));
			values.push_back(m.pcs->GetVisible(line));
			PushText(values, m.GetFoldDisplayText(line));
		}
		for (Sci::Line line = 0; line <= lines; line++) {
			values.push_back(static_cast<int64_t>(m.LineEndInSelection(line)));
			values.push_back(m.VirtualSpaceForLine(line));
			values.push_back(m.GetMark(line));
		}
		const ViewStateShared vss = d.GetViewState(&model);
		values.push_back(!vss ? 0 : (std::dynamic_pointer_cast<ModelState>(vss) ? 1 : 2));
		values.push_back(m.modelState != nullptr);
		if (m.modelState) {
			values.push_back(vss == m.modelState);
			PushHistory(values, m.modelState->historyForUndo);
			PushHistory(values, m.modelState->historyForRedo);
		}
	}

	int64_t Op(int op, const int64_t *a, const char *textArg, size_t textLength) {
		EditModel &m = model;
		Document &d = *m.pdoc;
		const std::string owned = textArg ? std::string(textArg, textLength) : std::string();
		const char *text = textArg ? owned.c_str() : nullptr;
		switch (op) {
		case 0: Snapshot(); return 0;
		case 1: m.EnsureModelState(); return d.InsertString(a[0], text, static_cast<Sci::Position>(textLength));
		case 2: m.EnsureModelState(); return d.DeleteChars(a[0], a[1]);
		case 3: m.EnsureModelState(); return d.Undo();
		case 4: m.EnsureModelState(); return d.Redo();
		case 5: d.BeginUndoAction(a[0] != 0); return 0;
		case 6: d.EndUndoAction(); return 0;
		case 7: return d.SetDBCSCodePage(static_cast<int>(a[0]));
		case 8: return d.AddMark(a[0], static_cast<int>(a[1]));
		case 9: d.ChangeHistorySet(a[0] != 0); return 0;
		case 10: return m.pcs->SetExpanded(a[0], a[1] != 0);
		case 11: return m.pcs->SetFoldDisplayText(a[0], text);
		case 12: return m.pcs->SetVisible(a[0], a[1], a[2] != 0);
		case 13: m.SetDefaultFoldDisplayText(text); return 0;
		case 14: m.foldDisplayTextStyle = static_cast<FoldDisplayTextStyle>(a[0]); return 0;
		case 15: m.bidirectional = static_cast<Bidirectional>(a[0]); return 0;
		case 16: m.changeHistoryOption = static_cast<ChangeHistoryOption>(a[0]); return 0;
		case 17: m.ChangeUndoSelectionHistory(static_cast<UndoSelectionHistoryOption>(a[0])); return 0;
		case 18: m.EnsureModelState(); return m.modelState != nullptr;
		case 19: m.sel.SetSelection(Sr(a)); return 0;
		case 20: m.sel.AddSelection(Sr(a)); return 0;
		case 21: m.braces[0] = a[0]; m.braces[1] = a[1]; return 0;
		case 22:
			// RememberCurrentSelectionForRedoOntoStack
			if (m.needRedoRemembered && (d.UndoSequenceDepth() == 0)) {
				m.EnsureModelState();
				if (m.modelState) {
					m.modelState->RememberSelectionForRedoOntoStack(d.UndoCurrent(), m.sel, watcher.topLine);
					m.needRedoRemembered = false;
				}
			}
			return 0;
		case 23: {
			if (!m.modelState)
				return -1;
			const SelectionWithScroll sws = m.modelState->SelectionFromStack(static_cast<int>(a[0]), a[1] ? UndoRedo::redo : UndoRedo::undo);
			PushString(values, sws.selection);
			values.push_back(sws.topLine);
			return 0;
		}
		case 24: watcher.topLine = a[0]; return 0;
		case 25: d.SetViewState(&model, std::make_shared<OtherViewState>()); return 0;
		case 26: d.SetViewState(&model, {}); m.modelState.reset(); return 0;
		case 27: d.SetReadOnly(a[0] != 0); return 0;
		case 28: m.pcs->Clear(); m.pcs->InsertLines(0, d.LinesTotal() - 1); return 0;
		case 29: m.foldFlags = static_cast<FoldFlag>(a[0]); m.imeInteraction = static_cast<IMEInteraction>(a[1]); return 0;
		default:
			break;
		}
		throw std::invalid_argument("unknown operation");
	}
};

template <typename Oracle>
int64_t RunOp(Oracle &o, int op, const int64_t *args, const char *text, size_t length, int *status) noexcept {
	o.values.clear();
	*status = 0;
	try {
		return o.Op(op, args, text, length);
	} catch (const std::runtime_error &) {
		*status = 2;
	} catch (...) {
		*status = 4;
	}
	return 0;
}

}

extern "C" {

void *notex_sel_oracle_new() noexcept {
	return new SelectionOracle();
}

void notex_sel_oracle_free(void *oracle) noexcept {
	delete static_cast<SelectionOracle *>(oracle);
}

int64_t notex_sel_oracle_op(void *oracle, int op, const int64_t *args, const char *text, size_t length, int *status) noexcept {
	return RunOp(*static_cast<SelectionOracle *>(oracle), op, args, text, length, status);
}

const int64_t *notex_sel_oracle_values(void *oracle, size_t *length) noexcept {
	SelectionOracle &o = *static_cast<SelectionOracle *>(oracle);
	*length = o.values.size();
	return o.values.data();
}

void *notex_model_oracle_new() noexcept {
	return new ModelOracle();
}

void notex_model_oracle_free(void *oracle) noexcept {
	delete static_cast<ModelOracle *>(oracle);
}

int64_t notex_model_oracle_op(void *oracle, int op, const int64_t *args, const char *text, size_t length, int *status) noexcept {
	return RunOp(*static_cast<ModelOracle *>(oracle), op, args, text, length, status);
}

const int64_t *notex_model_oracle_values(void *oracle, size_t *length) noexcept {
	ModelOracle &o = *static_cast<ModelOracle *>(oracle);
	*length = o.values.size();
	return o.values.data();
}

void *notex_key_map_oracle_new() noexcept {
	return new KeyMap();
}

void notex_key_map_oracle_free(void *map) noexcept {
	delete static_cast<KeyMap *>(map);
}

void notex_key_map_oracle_clear(void *map) noexcept {
	static_cast<KeyMap *>(map)->Clear();
}

void notex_key_map_oracle_assign(void *map, int key, int modifiers, int msg) noexcept {
	static_cast<KeyMap *>(map)->AssignCmdKey(static_cast<Keys>(key), static_cast<KeyMod>(modifiers), static_cast<Message>(msg));
}

int notex_key_map_oracle_find(const void *map, int key, int modifiers) noexcept {
	return static_cast<int>(static_cast<const KeyMap *>(map)->Find(static_cast<Keys>(key), static_cast<KeyMod>(modifiers)));
}

// Writes the map in its order as (key, modifiers, message) triples; returns the count.
size_t notex_key_map_oracle_dump(const void *map, int64_t *out, size_t capacity) noexcept {
	const std::map<KeyModifiers, Message> &kmap = static_cast<const KeyMap *>(map)->GetKeyMap();
	size_t count = 0;
	for (const auto &[km, msg] : kmap) {
		if ((count + 1) * 3 <= capacity) {
			out[count * 3] = static_cast<int64_t>(km.key);
			out[count * 3 + 1] = static_cast<int64_t>(km.modifiers);
			out[count * 3 + 2] = static_cast<int64_t>(msg);
		}
		count++;
	}
	return count;
}

// CaseConvert of one character: the length of its conversion, -1 when there is none.
int notex_case_oracle_convert(int character, int conversion, char *out, size_t capacity) noexcept {
	const char *converted = CaseConvert(character, static_cast<CaseConversion>(conversion));
	if (!converted)
		return -1;
	const size_t length = std::strlen(converted);
	std::memcpy(out, converted, std::min(length, capacity));
	return static_cast<int>(length);
}

// ConverterFor(conversion)->CaseConvertString. The buffer must have a byte beyond
// sizeConverted as the original writes one there when sizeConverted is 0.
size_t notex_case_oracle_convert_string(char *converted, size_t sizeConverted, const char *mixed, size_t lenMixed, int conversion) noexcept {
	return ConverterFor(static_cast<CaseConversion>(conversion))->CaseConvertString(converted, sizeConverted, mixed, lenMixed);
}

// The std::string overload of CaseConvertString; returns the converted length.
size_t notex_case_oracle_convert_std_string(const char *mixed, size_t lenMixed, int conversion, char *out, size_t capacity) noexcept {
	try {
		const std::string converted = CaseConvertString(std::string(mixed, lenMixed), static_cast<CaseConversion>(conversion));
		std::memcpy(out, converted.data(), std::min(converted.size(), capacity));
		return converted.size();
	} catch (...) {
		return SIZE_MAX;
	}
}

}
