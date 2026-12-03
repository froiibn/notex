#include <array>
#include <cstddef>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <limits>
#include <map>
#include <memory>
#include <new>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
namespace PortModel {
#include "edit_model_fixture.inc"
#include "../engine/scintilla_edit_model_policy.inc"
}
namespace OriginalModel {
#include "edit_model_fixture.inc"
#include "notex_reference_edit_model_policy.inc"
}

#ifdef NOTEX_EDIT_MODEL_ALLOCATION_TEST
static int failAllocation = -1;
void *operator new(size_t length) {
	if (failAllocation == 0) { failAllocation = -1; throw std::bad_alloc(); }
	if (failAllocation > 0) --failAllocation;
	if (void *value = std::malloc(length ? length : 1)) return value;
	throw std::bad_alloc();
}
void operator delete(void *value) noexcept { std::free(value); }
void operator delete(void *value, size_t) noexcept { std::free(value); }
#endif

namespace {
bool Same(const PortModel::ModelState &port, const OriginalModel::ModelState &original) {
	for (int undo = 0; undo < 2; ++undo) {
		const auto &a = undo ? port.historyForUndo : port.historyForRedo;
		const auto &b = undo ? original.historyForUndo : original.historyForRedo;
		if (a.indexCurrent != b.indexCurrent || a.ssCurrent != b.ssCurrent || a.stack.size() != b.stack.size()) return false;
		auto second = b.stack.begin();
		for (const auto &[key, value] : a.stack) { if (key != second->first || value.selection != second->second.selection || value.topLine != second->second.topLine) return false; ++second; }
	}
	for (int index = -5; index < 40; ++index) for (int history = -1; history < 3; ++history) {
		const auto a = port.SelectionFromStack(index, static_cast<PortModel::UndoRedo>(history));
		const auto b = original.SelectionFromStack(index, static_cast<OriginalModel::UndoRedo>(history));
		if (a.selection != b.selection || a.topLine != b.topLine) return false;
	}
	return true;
}
bool State() {
	PortModel::ModelState port; OriginalModel::ModelState original;
	PortModel::Selection a; OriginalModel::Selection b;
	unsigned seed = 0xA5D312E4;
	for (int iteration = 0; iteration < 2000; ++iteration) {
		seed = seed * 1664525U + 1013904223U;
		const int index = static_cast<int>((seed >> 7) % 32) - 3;
		const ptrdiff_t top = static_cast<int>(seed % 1000) - 100;
		a.text = b.text = std::string(seed % 60, static_cast<char>(seed % 256));
		switch (seed % 6) {
		case 0: port.RememberSelectionForUndo(index, a); original.RememberSelectionForUndo(index, b); break;
		case 1: port.ForgetSelectionForUndo(); original.ForgetSelectionForUndo(); break;
		case 2: port.RememberSelectionOntoStack(index, top); original.RememberSelectionOntoStack(index, top); break;
		case 3: port.RememberSelectionForRedoOntoStack(index, a, top); original.RememberSelectionForRedoOntoStack(index, b, top); break;
		case 4: port.TruncateUndo(index); original.TruncateUndo(index); break;
		case 5:
			port.RememberSelectionForUndo(index, a); original.RememberSelectionForUndo(index, b);
			port.RememberSelectionOntoStack(index + 1, top); original.RememberSelectionOntoStack(index + 1, top); break;
		}
		if (!Same(port, original)) return false;
	}
	// Public native fields retain their authoritative contents, including sparse holes.
	for (int index : {0, 2, 4, 8}) { port.historyForUndo.stack[index] = {"public", index}; original.historyForUndo.stack[index] = {"public", index}; }
	port.TruncateUndo(3); original.TruncateUndo(3);
	if (!Same(port, original) || !port.historyForUndo.stack.count(4)) return false;
	a.fail = b.fail = true;
	bool first = false, second = false;
	try { port.RememberSelectionForUndo(99, a); } catch (const std::runtime_error &) { first = true; }
	try { original.RememberSelectionForUndo(99, b); } catch (const std::runtime_error &) { second = true; }
	return first && second && Same(port, original) && port.historyForUndo.indexCurrent == 99;
}
template <typename A, typename B> bool TraceEqual(const A &a, const B &b) { return a.size == b.size && std::equal(a.entries.begin(), a.entries.begin() + a.size, b.entries.begin()); }
bool TextEqual(const char *a, const char *b) { return (!a || !b) ? a == b : std::strcmp(a, b) == 0; }
bool Model() {
	PortModel::EditModel port; OriginalModel::EditModel original;
	PortModel::MockDocument a; OriginalModel::MockDocument b;
	port.pdoc = &a; original.pdoc = &b;
	port.pcs->trace = &a.trace; original.pcs->trace = &b.trace;
	port.sel.trace = &a.trace; original.sel.trace = &b.trace;
	for (const int bidi : {0, 1, 2, 3, -1}) for (const int page : {0, 932, 1252, 65001, -1}) {
		port.bidirectional = original.bidirectional = static_cast<Scintilla::Bidirectional>(bidi);
		a.dbcsCodePage = b.dbcsCodePage = page;
		if (port.BidirectionalEnabled() != original.BidirectionalEnabled() || port.BidirectionalR2L() != original.BidirectionalR2L()) return false;
		const auto first = port.CurrentSurfaceMode(); const auto second = original.CurrentSurfaceMode();
		if (first.codePage != second.codePage || first.bidiR2L != second.bidiR2L) return false;
	}
	for (const char *text : std::array<const char *, 5>{nullptr, "", "default", "한글", "\0tail"}) {
		port.SetDefaultFoldDisplayText(text); original.SetDefaultFoldDisplayText(text);
		if (!TextEqual(port.GetDefaultFoldDisplayText(), original.GetDefaultFoldDisplayText())) return false;
		for (const int style : {0, 1, 2, 3}) for (const bool expanded : {false, true}) for (const char *override : std::array<const char *, 3>{nullptr, "", "custom"}) {
			port.foldDisplayTextStyle = original.foldDisplayTextStyle = static_cast<Scintilla::FoldDisplayTextStyle>(style);
			port.pcs->expanded = original.pcs->expanded = expanded;
			port.pcs->text = override ? std::make_optional<std::string>(override) : std::nullopt;
			original.pcs->text = override ? std::make_optional<std::string>(override) : std::nullopt;
			a.trace.size = b.trace.size = 0;
			if (!TextEqual(port.GetFoldDisplayText(9), original.GetFoldDisplayText(9)) || !TraceEqual(a.trace, b.trace)) return false;
		}
	}
	port.SetDefaultFoldDisplayText("self input"); original.SetDefaultFoldDisplayText("self input");
	port.SetDefaultFoldDisplayText(port.GetDefaultFoldDisplayText() + 1); original.SetDefaultFoldDisplayText(original.GetDefaultFoldDisplayText() + 1);
	if (!TextEqual(port.GetDefaultFoldDisplayText(), original.GetDefaultFoldDisplayText())) return false;
	for (int line = -5; line < 12; ++line) for (int option = 0; option < 16; ++option) {
		a.trace.size = b.trace.size = 0;
		port.changeHistoryOption = original.changeHistoryOption = static_cast<Scintilla::ChangeHistoryOption>(option);
		if (static_cast<int>(port.LineEndInSelection(line)) != static_cast<int>(original.LineEndInSelection(line)) ||
			port.VirtualSpaceForLine(line) != original.VirtualSpaceForLine(line) || port.GetMark(line) != original.GetMark(line) || !TraceEqual(a.trace, b.trace)) return false;
	}
	// Disabled bidi and hidden folds must not touch a missing native binding.
	port.bidirectional = original.bidirectional = Scintilla::Bidirectional::Disabled;
	port.pdoc = nullptr; original.pdoc = nullptr;
	if (port.BidirectionalEnabled() || original.BidirectionalEnabled()) return false;
	port.pdoc = &a; original.pdoc = &b;
	return true;
}
bool SharedState() {
	for (int option = 0; option < 4; ++option) for (int existing = 0; existing < 3; ++existing) {
		PortModel::EditModel port; OriginalModel::EditModel original;
		PortModel::MockDocument a; OriginalModel::MockDocument b;
		port.pdoc = &a; original.pdoc = &b;
		port.undoSelectionHistoryOption = original.undoSelectionHistoryOption = static_cast<Scintilla::UndoSelectionHistoryOption>(option);
		if (existing == 1) { a.views[&port] = std::make_shared<PortModel::ModelState>(); b.views[&original] = std::make_shared<OriginalModel::ModelState>(); }
		if (existing == 2) { a.views[&port] = std::make_shared<PortModel::OtherState>(); b.views[&original] = std::make_shared<OriginalModel::OtherState>(); }
		for (int repeat = 0; repeat < 3; ++repeat) {
			port.EnsureModelState(); original.EnsureModelState();
			if (static_cast<bool>(port.modelState) != static_cast<bool>(original.modelState) || a.views.size() != b.views.size() || !TraceEqual(a.trace, b.trace)) return false;
		}
		port.ChangeUndoSelectionHistory(Scintilla::UndoSelectionHistoryOption::Disabled); original.ChangeUndoSelectionHistory(Scintilla::UndoSelectionHistoryOption::Disabled);
		if (port.modelState || original.modelState || a.views.size() != b.views.size() || !TraceEqual(a.trace, b.trace)) return false;
	}
	PortModel::EditModel port; OriginalModel::EditModel original;
	PortModel::MockDocument a; OriginalModel::MockDocument b;
	port.pdoc = &a; original.pdoc = &b;
	port.undoSelectionHistoryOption = original.undoSelectionHistoryOption = Scintilla::UndoSelectionHistoryOption::Enabled;
	a.failSet = b.failSet = true;
	bool first = false, second = false;
	try { port.EnsureModelState(); } catch (const std::runtime_error &) { first = true; }
	try { original.EnsureModelState(); } catch (const std::runtime_error &) { second = true; }
	return first && second && port.modelState && original.modelState && TraceEqual(a.trace, b.trace);
}
bool AllocationFailure() {
#ifdef NOTEX_EDIT_MODEL_ALLOCATION_TEST
	for (int fail = 0; fail < 10; ++fail) {
		PortModel::ModelState port; OriginalModel::ModelState original;
		PortModel::Selection a; OriginalModel::Selection b;
		a.text = b.text = std::string(4096, 's');
		bool first = false, second = false;
		failAllocation = fail;
		try { port.RememberSelectionForUndo(3, a); port.RememberSelectionOntoStack(4, 50); port.RememberSelectionForRedoOntoStack(4, a, 70); } catch (const std::bad_alloc &) { first = true; }
		failAllocation = fail;
		try { original.RememberSelectionForUndo(3, b); original.RememberSelectionOntoStack(4, 50); original.RememberSelectionForRedoOntoStack(4, b, 70); } catch (const std::bad_alloc &) { second = true; }
		failAllocation = -1;
		if (first != second || !Same(port, original)) return false;
	}
#endif
	return true;
}
}
extern "C" bool notex_compare_edit_model_reference() {
	if (!State() || !Model() || !SharedState() || !AllocationFailure()) { std::fputs("EditModel/ModelState policy comparison failed\n", stderr); return false; }
	std::puts("PASS original EditModel/ModelState: sparse undo history, coalescing, folds, bidi, callbacks, ownership and exceptions");
	return true;
}
