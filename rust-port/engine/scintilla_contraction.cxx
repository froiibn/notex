// Native backing stores and virtual ABI for Rust display-line contraction.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#include "UniqueString.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "SparseVector.h"
#include "ContractionState.h"

using namespace Scintilla::Internal;

struct ContractionOperations {
	void *(*allocate)();
	void (*release)(void *);
	ptrdiff_t (*partitions)(const void *);
	ptrdiff_t (*displayPosition)(const void *, ptrdiff_t);
	ptrdiff_t (*displayPartition)(const void *, ptrdiff_t);
	void (*insertPartition)(void *, ptrdiff_t, ptrdiff_t);
	void (*deletePartition)(void *, ptrdiff_t);
	void (*shiftDisplay)(void *, ptrdiff_t, ptrdiff_t);
	void (*insertDefaults)(void *, ptrdiff_t);
	void (*deleteDefaults)(void *, ptrdiff_t);
	bool (*visible)(const void *, ptrdiff_t);
	bool (*allVisible)(const void *);
	void (*setVisible)(void *, ptrdiff_t, ptrdiff_t, bool);
	bool (*expanded)(const void *, ptrdiff_t);
	void (*setExpanded)(void *, ptrdiff_t, bool);
	bool (*expandAll)(void *);
	ptrdiff_t (*expandedEnd)(const void *, ptrdiff_t);
	int (*height)(const void *, ptrdiff_t);
	void (*setHeight)(void *, ptrdiff_t, int);
	const char *(*foldText)(const void *, ptrdiff_t);
	void (*setFoldText)(void *, ptrdiff_t, const char *);
};

struct ContractionState {
	ptrdiff_t simpleLines;
	void *data;
	const ContractionOperations *ops;
};

extern "C" {
void notex_contraction_clear(ContractionState *state) noexcept;
ptrdiff_t notex_contraction_lines(const ContractionState *state) noexcept;
ptrdiff_t notex_contraction_displayed(const ContractionState *state) noexcept;
ptrdiff_t notex_contraction_display_from(const ContractionState *state, ptrdiff_t line) noexcept;
ptrdiff_t notex_contraction_display_sub(const ContractionState *state, ptrdiff_t line, ptrdiff_t subline) noexcept;
ptrdiff_t notex_contraction_display_last(const ContractionState *state, ptrdiff_t line) noexcept;
ptrdiff_t notex_contraction_doc_from(const ContractionState *state, ptrdiff_t line) noexcept;
void notex_contraction_insert(ContractionState *state, ptrdiff_t line, ptrdiff_t count);
void notex_contraction_delete(ContractionState *state, ptrdiff_t line, ptrdiff_t count);
bool notex_contraction_visible(const ContractionState *state, ptrdiff_t line) noexcept;
bool notex_contraction_set_visible(ContractionState *state, ptrdiff_t first, ptrdiff_t last, bool visible);
bool notex_contraction_hidden(const ContractionState *state) noexcept;
const char *notex_contraction_fold_text(const ContractionState *state, ptrdiff_t line) noexcept;
bool notex_contraction_set_fold_text(ContractionState *state, ptrdiff_t line, const char *text);
bool notex_contraction_expanded(const ContractionState *state, ptrdiff_t line) noexcept;
bool notex_contraction_set_expanded(ContractionState *state, ptrdiff_t line, bool expanded);
bool notex_contraction_expand_all(ContractionState *state);
ptrdiff_t notex_contraction_next(const ContractionState *state, ptrdiff_t line) noexcept;
int notex_contraction_height(const ContractionState *state, ptrdiff_t line) noexcept;
bool notex_contraction_set_height(ContractionState *state, ptrdiff_t line, int height);
void notex_contraction_show_all(ContractionState *state) noexcept;
}

namespace {

template <typename Line>
struct Storage {
	RunStyles<Line, char> visible;
	RunStyles<Line, char> expanded;
	RunStyles<Line, int> heights;
	SparseVector<UniqueString> foldTexts;
	Partitioning<Line> display{4};

	static const Storage &Read(const void *data) noexcept {
		return *static_cast<const Storage *>(data);
	}

	static Storage &Write(void *data) noexcept {
		return *static_cast<Storage *>(data);
	}

	static const ContractionOperations &Operations() noexcept {
		static const ContractionOperations operations{
			[]() -> void * { return new Storage(); },
			[](void *data) { delete static_cast<Storage *>(data); },
			[](const void *data) -> ptrdiff_t { return Read(data).display.Partitions(); },
			[](const void *data, ptrdiff_t line) -> ptrdiff_t {
				return Read(data).display.PositionFromPartition(static_cast<Line>(line));
			},
			[](const void *data, ptrdiff_t line) -> ptrdiff_t {
				return Read(data).display.PartitionFromPosition(static_cast<Line>(line));
			},
			[](void *data, ptrdiff_t line, ptrdiff_t display) {
				Write(data).display.InsertPartition(static_cast<Line>(line), static_cast<Line>(display));
			},
			[](void *data, ptrdiff_t line) {
				Write(data).display.RemovePartition(static_cast<Line>(line));
			},
			[](void *data, ptrdiff_t line, ptrdiff_t delta) {
				Write(data).display.InsertText(static_cast<Line>(line), static_cast<Line>(delta));
			},
			[](void *data, ptrdiff_t line) {
				auto &storage = Write(data);
				const auto position = static_cast<Line>(line);
				storage.visible.InsertSpace(position, 1);
				storage.visible.SetValueAt(position, 1);
				storage.expanded.InsertSpace(position, 1);
				storage.expanded.SetValueAt(position, 1);
				storage.heights.InsertSpace(position, 1);
				storage.heights.SetValueAt(position, 1);
				storage.foldTexts.InsertSpace(position, 1);
				storage.foldTexts.SetValueAt(position, nullptr);
			},
			[](void *data, ptrdiff_t line) {
				auto &storage = Write(data);
				const auto position = static_cast<Line>(line);
				storage.visible.DeleteRange(position, 1);
				storage.expanded.DeleteRange(position, 1);
				storage.heights.DeleteRange(position, 1);
				storage.foldTexts.DeletePosition(position);
			},
			[](const void *data, ptrdiff_t line) {
				return Read(data).visible.ValueAt(static_cast<Line>(line)) == 1;
			},
			[](const void *data) { return Read(data).visible.AllSameAs(1); },
			[](void *data, ptrdiff_t line, ptrdiff_t length, bool visible) {
				Write(data).visible.FillRange(static_cast<Line>(line), visible, static_cast<Line>(length));
			},
			[](const void *data, ptrdiff_t line) {
				return Read(data).expanded.ValueAt(static_cast<Line>(line)) == 1;
			},
			[](void *data, ptrdiff_t line, bool expanded) {
				Write(data).expanded.SetValueAt(static_cast<Line>(line), expanded);
			},
			[](void *data) {
				auto &expanded = Write(data).expanded;
				return expanded.FillRange(0, 1, expanded.Length()).changed;
			},
			[](const void *data, ptrdiff_t line) -> ptrdiff_t {
				return Read(data).expanded.EndRun(static_cast<Line>(line));
			},
			[](const void *data, ptrdiff_t line) {
				return Read(data).heights.ValueAt(static_cast<Line>(line));
			},
			[](void *data, ptrdiff_t line, int height) {
				Write(data).heights.SetValueAt(static_cast<Line>(line), height);
			},
			[](const void *data, ptrdiff_t line) {
				return Read(data).foldTexts.ValueAt(line).get();
			},
			[](void *data, ptrdiff_t line, const char *text) {
				Write(data).foldTexts.SetValueAt(line, IsNullOrEmpty(text) ? UniqueString() : UniqueStringCopy(text));
			},
		};
		return operations;
	}
};

template <typename Line>
class NativeContraction final : public IContractionState {
	ContractionState state{1, nullptr, &Storage<Line>::Operations()};

public:
	~NativeContraction() override { Clear(); }
	void Clear() noexcept override { notex_contraction_clear(&state); }
	Sci::Line LinesInDoc() const noexcept override { return notex_contraction_lines(&state); }
	Sci::Line LinesDisplayed() const noexcept override { return notex_contraction_displayed(&state); }
	Sci::Line DisplayFromDoc(Sci::Line line) const noexcept override { return notex_contraction_display_from(&state, line); }
	Sci::Line DisplayFromDocSub(Sci::Line line, Sci::Line subline) const noexcept override {
		return notex_contraction_display_sub(&state, line, subline);
	}
	Sci::Line DisplayLastFromDoc(Sci::Line line) const noexcept override { return notex_contraction_display_last(&state, line); }
	Sci::Line DocFromDisplay(Sci::Line line) const noexcept override { return notex_contraction_doc_from(&state, line); }
	void InsertLines(Sci::Line line, Sci::Line count) override { notex_contraction_insert(&state, line, static_cast<Line>(count)); }
	void DeleteLines(Sci::Line line, Sci::Line count) override { notex_contraction_delete(&state, line, static_cast<Line>(count)); }
	bool GetVisible(Sci::Line line) const noexcept override { return notex_contraction_visible(&state, line); }
	bool SetVisible(Sci::Line first, Sci::Line last, bool visible) override {
		return notex_contraction_set_visible(&state, first, last, visible);
	}
	bool HiddenLines() const noexcept override { return notex_contraction_hidden(&state); }
	const char *GetFoldDisplayText(Sci::Line line) const noexcept override { return notex_contraction_fold_text(&state, line); }
	bool SetFoldDisplayText(Sci::Line line, const char *text) override { return notex_contraction_set_fold_text(&state, line, text); }
	bool GetExpanded(Sci::Line line) const noexcept override { return notex_contraction_expanded(&state, line); }
	bool SetExpanded(Sci::Line line, bool expanded) override { return notex_contraction_set_expanded(&state, line, expanded); }
	bool ExpandAll() override { return notex_contraction_expand_all(&state); }
	Sci::Line ContractedNext(Sci::Line line) const noexcept override { return notex_contraction_next(&state, line); }
	int GetHeight(Sci::Line line) const noexcept override { return notex_contraction_height(&state, line); }
	bool SetHeight(Sci::Line line, int height) override { return notex_contraction_set_height(&state, line, height); }
	void ShowAll() noexcept override { notex_contraction_show_all(&state); }
};

}

std::unique_ptr<IContractionState> Scintilla::Internal::ContractionStateCreate(bool largeDocument) {
	if (largeDocument)
		return std::make_unique<NativeContraction<Sci::Line>>();
	return std::make_unique<NativeContraction<int>>();
}
