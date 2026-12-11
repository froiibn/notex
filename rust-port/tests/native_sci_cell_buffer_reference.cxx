// Oracle for the Rust document layer (rust-port/src/sci): the original Scintilla
// CellBuffer, UndoHistory, ChangeHistory, RunStyles, SplitVector, Partitioning and
// SparseVector, compiled unchanged from the pinned upstream sources. The build
// defines Scintilla as NotexDocumentOracle so none of these symbols meet the
// product's adapted copies. tests/sci_cell_buffer_reference.rs drives the same
// operations on both and compares every observable result.

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <cassert>
#include <climits>
#include <cstdarg>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <optional>
#include <algorithm>
#include <memory>

#include "ScintillaTypes.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/SparseVector.h"
#include "scintilla/src/ChangeHistory.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/UndoHistory.h"

namespace Scintilla::Internal::Platform {
// CellBuffer reports bad ranges through DebugPrintf; the oracle stays quiet.
void DebugPrintf(const char *, ...) noexcept {}
}

using namespace Scintilla;
using namespace Scintilla::Internal;

namespace {

struct RecordingPerLine final : PerLine {
	std::vector<intptr_t> log;
	void Record(intptr_t kind, intptr_t line, intptr_t lines) {
		log.push_back(kind);
		log.push_back(line);
		log.push_back(lines);
	}
	void Init() override { Record(0, 0, 0); }
	void InsertLine(Sci::Line line) override { Record(1, line, 0); }
	void InsertLines(Sci::Line line, Sci::Line lines) override { Record(2, line, lines); }
	void RemoveLine(Sci::Line line) override { Record(3, line, 0); }
};

struct Oracle {
	CellBuffer cb;
	RecordingPerLine perLine;
	std::string bytes;
	Oracle(bool hasStyles, bool largeDocument) : cb(hasStyles, largeDocument) {
		cb.SetPerLine(&perLine);
	}
};

struct Structures {
	Partitioning<ptrdiff_t> p64;
	Partitioning<int> p32;
	RunStyles<ptrdiff_t, int> rs64;
	RunStyles<int, char> rs32;
	SparseVector<int> sv;
};

intptr_t ActionResult(Oracle &o, const Action &action, intptr_t *out) {
	out[0] = action.mayCoalesce;
	out[1] = action.position;
	out[2] = action.lenData;
	if (action.data && action.lenData > 0) {
		o.bytes.assign(action.data, action.lenData);
	}
	return static_cast<intptr_t>(action.at);
}

intptr_t CallCell(Oracle &o, int op, intptr_t a, intptr_t b, intptr_t c, const char *text, intptr_t length, intptr_t *out) {
	CellBuffer &cb = o.cb;
	switch (op) {
	case 0: return cb.Length();
	case 1: return static_cast<unsigned char>(cb.CharAt(a));
	case 2: return static_cast<unsigned char>(cb.StyleAt(a));
	case 3: return cb.Lines();
	case 4: return cb.LineStart(a);
	case 5: return cb.LineEnd(a);
	case 6: return cb.LineFromPosition(a);
	case 7: return cb.IndexLineStart(a, static_cast<LineCharacterIndexType>(b));
	case 8: return cb.LineFromPositionIndex(a, static_cast<LineCharacterIndexType>(b));
	case 9: return static_cast<intptr_t>(cb.LineCharacterIndex());
	case 10: return cb.GapPosition();
	case 11: cb.SetUTF8Substance(a != 0); return 0;
	case 12: cb.SetLineEndTypes(static_cast<LineEndType>(a)); return 0;
	case 13: cb.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(a)); return 0;
	case 14: cb.ReleaseLineCharacterIndex(static_cast<LineCharacterIndexType>(a)); return 0;
	case 15: cb.AllocateLines(a); return 0;
	case 16: cb.Allocate(a); return 0;
	case 17: {
		bool startSequence = c != 0;
		const char *data = cb.InsertString(a, text, length, startSequence);
		if (data == text) {
			out[0] = 1;
		} else if (!data) {
			out[0] = 2;
		} else {
			o.bytes.assign(data, length);
		}
		return startSequence;
	}
	case 18: {
		bool startSequence = c != 0;
		const char *data = cb.DeleteChars(a, b, startSequence);
		if (!data) {
			out[0] = 1;
		} else {
			o.bytes.assign(data, b);
		}
		return startSequence;
	}
	case 19: {
		const ChangedRange cr = cb.SetStyles(a, text, length);
		out[0] = cr.end;
		return cr.start;
	}
	case 20: {
		const ChangedRange cr = cb.SetStyleFor(a, b, static_cast<char>(c));
		out[0] = cr.end;
		return cr.start;
	}
	case 21: cb.SetReadOnly(a != 0); return 0;
	case 22: return cb.IsReadOnly();
	case 23: cb.SetSavePoint(); return 0;
	case 24: return cb.IsSavePoint();
	case 25: cb.TentativeStart(); return 0;
	case 26: cb.TentativeCommit(); return 0;
	case 27: return cb.TentativeActive();
	case 28: return cb.TentativeSteps();
	case 29: return cb.SetUndoCollection(a != 0);
	case 30: return cb.IsCollectingUndo();
	case 31: cb.BeginUndoAction(a != 0); return 0;
	case 32: cb.EndUndoAction(); return 0;
	case 33: return cb.UndoSequenceDepth();
	case 34: return cb.AfterUndoSequenceStart();
	case 35: cb.AddUndoAction(a, b != 0); return 0;
	case 36: cb.DeleteUndoHistory(); return 0;
	case 37: return cb.CanUndo();
	case 38: return cb.StartUndo();
	case 39: return ActionResult(o, cb.GetUndoStep(), out);
	case 40: cb.PerformUndoStep(); return 0;
	case 41: return cb.CanRedo();
	case 42: return cb.StartRedo();
	case 43: return ActionResult(o, cb.GetRedoStep(), out);
	case 44: cb.PerformRedoStep(); return 0;
	case 45: return cb.UndoActions();
	case 46: cb.SetUndoSavePoint(static_cast<int>(a)); return 0;
	case 47: return cb.UndoSavePoint();
	case 48: cb.SetUndoDetach(static_cast<int>(a)); return 0;
	case 49: return cb.UndoDetach();
	case 50: cb.SetUndoTentative(static_cast<int>(a)); return 0;
	case 51: return cb.UndoTentative();
	case 52: cb.SetUndoCurrent(static_cast<int>(a)); return 0;
	case 53: return cb.UndoCurrent();
	case 54: return cb.UndoActionType(static_cast<int>(a));
	case 55: return cb.UndoActionPosition(static_cast<int>(a));
	case 56: {
		const std::string_view sv = cb.UndoActionText(static_cast<int>(a));
		o.bytes.assign(sv.data(), sv.length());
		return static_cast<intptr_t>(sv.length());
	}
	case 57: cb.PushUndoActionType(static_cast<int>(a), b); return 0;
	case 58: cb.ChangeLastUndoActionText(length, text); return 0;
	case 59: cb.ChangeHistorySet(a != 0); return 0;
	case 60: return cb.EditionAt(a);
	case 61: return cb.EditionEndRun(a);
	case 62: return cb.EditionDeletesAt(a);
	case 63: return cb.EditionNextDelete(a);
	case 64: return cb.ContainsLineEnd(text, length);
	case 65:
		o.bytes.assign(b, 'Z');
		cb.GetCharRange(o.bytes.data(), a, b);
		return 0;
	case 66:
		o.bytes.assign(b, 'Z');
		cb.GetStyleRange(reinterpret_cast<unsigned char *>(o.bytes.data()), a, b);
		return 0;
	case 67: return cb.IsLarge();
	case 68: return cb.HasStyles();
	case 69: {
		const SplitView view = cb.AllView();
		out[0] = view.length1;
		for (size_t i = 0; i < view.length; i++) {
			o.bytes.push_back(view.CharAt(i));
		}
		return static_cast<intptr_t>(view.length);
	}
	case 70: {
		const char *p = cb.BufferPointer();
		o.bytes.assign(p, cb.Length() + 1);
		return 0;
	}
	case 71: {
		const char *p = cb.RangePointer(a, b);
		o.bytes.assign(p, b);
		return 0;
	}
	case 72: return static_cast<intptr_t>(cb.GetLineEndTypes());
	default: throw std::logic_error("unknown cell buffer operation");
	}
}

template <typename T>
intptr_t CallPartitioning(Partitioning<T> &p, int op, intptr_t a, intptr_t b, const intptr_t *values, size_t count) {
	switch (op) {
	case 0: return p.Partitions();
	case 1: return p.Length();
	case 2: p.InsertPartition(static_cast<T>(a), static_cast<T>(b)); return 0;
	case 3: p.SetPartitionStartPosition(static_cast<T>(a), static_cast<T>(b)); return 0;
	case 4: p.InsertText(static_cast<T>(a), static_cast<T>(b)); return 0;
	case 5: p.RemovePartition(static_cast<T>(a)); return 0;
	case 6: return p.PositionFromPartition(static_cast<T>(a));
	case 7: return p.PartitionFromPosition(static_cast<T>(a));
	case 8: p.DeleteAll(); return 0;
	case 9: p.ReAllocate(a); return 0;
	case 10:
		if constexpr (sizeof(T) == sizeof(ptrdiff_t)) {
			p.InsertPartitions(static_cast<T>(a), reinterpret_cast<const T *>(values), count);
		} else {
			p.InsertPartitionsWithCast(static_cast<T>(a), values, count);
		}
		return 0;
	default: throw std::logic_error("unknown partitioning operation");
	}
}

template <typename D, typename S>
intptr_t CallRunStyles(RunStyles<D, S> &rs, int op, intptr_t a, intptr_t b, intptr_t c, intptr_t *out) {
	switch (op) {
	case 0: return rs.Length();
	case 1: return rs.ValueAt(static_cast<D>(a));
	case 2: return rs.FindNextChange(static_cast<D>(a), static_cast<D>(b));
	case 3: return rs.StartRun(static_cast<D>(a));
	case 4: return rs.EndRun(static_cast<D>(a));
	case 5: {
		const FillResult<D> result = rs.FillRange(static_cast<D>(a), static_cast<S>(b), static_cast<D>(c));
		out[0] = result.position;
		out[1] = result.fillLength;
		return result.changed;
	}
	case 6: rs.SetValueAt(static_cast<D>(a), static_cast<S>(b)); return 0;
	case 7: rs.InsertSpace(static_cast<D>(a), static_cast<D>(b)); return 0;
	case 8: rs.DeleteAll(); return 0;
	case 9: rs.DeleteRange(static_cast<D>(a), static_cast<D>(b)); return 0;
	case 10: return rs.Runs();
	case 11: return rs.AllSame();
	case 12: return rs.AllSameAs(static_cast<S>(a));
	case 13: return rs.Find(static_cast<S>(a), static_cast<D>(b));
	case 14: rs.Check(); return 0;
	default: throw std::logic_error("unknown run styles operation");
	}
}

intptr_t CallSparse(SparseVector<int> &sv, int op, intptr_t a, intptr_t b) {
	switch (op) {
	case 0: return sv.Length();
	case 1: return sv.Elements();
	case 2: return sv.PositionOfElement(a);
	case 3: return sv.ElementFromPosition(a);
	case 4: return sv.ValueAt(a);
	case 5: sv.SetValueAt(a, static_cast<int>(b)); return 0;
	case 6: sv.InsertSpace(a, b); return 0;
	case 7: sv.DeletePosition(a); return 0;
	case 8: sv.DeleteAll(); return 0;
	case 9: sv.DeleteRange(a, b); return 0;
	case 10: return sv.PositionNext(a);
	case 11: return sv.IndexAfter(a);
	case 12: return sv.Extract(a);
	default: throw std::logic_error("unknown sparse vector operation");
	}
}

}

extern "C" {

void *notex_sci_oracle_new(int hasStyles, int largeDocument) {
	return new Oracle(hasStyles != 0, largeDocument != 0);
}

void notex_sci_oracle_free(void *handle) {
	delete static_cast<Oracle *>(handle);
}

intptr_t notex_sci_oracle_call(void *handle, int op, intptr_t a, intptr_t b, intptr_t c,
	const char *text, intptr_t length, intptr_t *out, int *failed) {
	Oracle &o = *static_cast<Oracle *>(handle);
	*failed = 0;
	out[0] = out[1] = out[2] = 0;
	o.bytes.clear();
	try {
		return CallCell(o, op, a, b, c, text, length, out);
	} catch (const std::exception &) {
		*failed = 1;
	}
	return 0;
}

void notex_sci_oracle_bytes(void *handle, const char **data, size_t *length) {
	const Oracle &o = *static_cast<Oracle *>(handle);
	*data = o.bytes.data();
	*length = o.bytes.size();
}

void notex_sci_oracle_per_line(void *handle, const intptr_t **data, size_t *length) {
	const Oracle &o = *static_cast<Oracle *>(handle);
	*data = o.perLine.log.data();
	*length = o.perLine.log.size();
}

void notex_sci_oracle_clear_per_line(void *handle) {
	static_cast<Oracle *>(handle)->perLine.log.clear();
}

void *notex_sci_structures_new() {
	return new Structures();
}

void notex_sci_structures_free(void *handle) {
	delete static_cast<Structures *>(handle);
}

intptr_t notex_sci_structures_call(void *handle, int kind, int op, intptr_t a, intptr_t b, intptr_t c,
	const intptr_t *values, size_t count, intptr_t *out, int *failed) {
	Structures &s = *static_cast<Structures *>(handle);
	*failed = 0;
	out[0] = out[1] = 0;
	try {
		switch (kind) {
		case 0: return CallPartitioning(s.p64, op, a, b, values, count);
		case 1: return CallPartitioning(s.p32, op, a, b, values, count);
		case 2: return CallRunStyles(s.rs64, op, a, b, c, out);
		case 3: return CallRunStyles(s.rs32, op, a, b, c, out);
		case 4: return CallSparse(s.sv, op, a, b);
		default: throw std::logic_error("unknown structure");
		}
	} catch (const std::exception &) {
		*failed = 1;
	}
	return 0;
}

}
