// Native decoration objects and view ABI for Rust indicator management.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstddef>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "Decoration.h"

struct DecorationEntry {
	void *decoration;
	int indicator;
};

struct DecorationFilled {
	ptrdiff_t position;
	ptrdiff_t length;
	bool changed;
};

struct DecorationOperations {
	void *(*create)(int, ptrdiff_t);
	void (*release)(void *);
	bool (*empty)(const void *);
	DecorationFilled (*fill)(void *, ptrdiff_t, int, ptrdiff_t);
	void (*insert)(void *, ptrdiff_t, ptrdiff_t);
	void (*erase)(void *, ptrdiff_t, ptrdiff_t);
	int (*value)(const void *, ptrdiff_t);
	ptrdiff_t (*start)(const void *, ptrdiff_t);
	ptrdiff_t (*end)(const void *, ptrdiff_t);
	void (*view)(void *, const DecorationEntry *, size_t);
};

extern "C" {
void *notex_decoration_create(void *view, const DecorationOperations *ops);
void notex_decoration_release(void *state) noexcept;
void notex_decoration_set_indicator(void *state, int indicator) noexcept;
int notex_decoration_indicator(const void *state) noexcept;
void notex_decoration_set_current_value(void *state, int value) noexcept;
int notex_decoration_current_value(const void *state) noexcept;
DecorationFilled notex_decoration_fill(void *state, ptrdiff_t position, int value, ptrdiff_t length);
void notex_decoration_insert(void *state, ptrdiff_t position, ptrdiff_t length);
void notex_decoration_delete(void *state, ptrdiff_t position, ptrdiff_t length);
void notex_decoration_delete_lexer(void *state, int container);
int notex_decoration_mask(const void *state, ptrdiff_t position, int ime) noexcept;
int notex_decoration_value(const void *state, int indicator, ptrdiff_t position) noexcept;
ptrdiff_t notex_decoration_start(const void *state, int indicator, ptrdiff_t position) noexcept;
ptrdiff_t notex_decoration_end(const void *state, int indicator, ptrdiff_t position) noexcept;
bool notex_decoration_clicked(const void *state) noexcept;
void notex_decoration_set_clicked(void *state, bool clicked) noexcept;
}

namespace Scintilla::Internal {

namespace {

template <typename Position>
class Decoration final : public IDecoration {
	const int indicator;

public:
	RunStyles<Position, int> runs;

	explicit Decoration(int indicator_) : indicator(indicator_) {}
	bool Empty() const noexcept override { return runs.Runs() == 1 && runs.AllSameAs(0); }
	int Indicator() const noexcept override { return indicator; }
	Sci::Position Length() const noexcept override { return runs.Length(); }
	int ValueAt(Sci::Position position) const noexcept override { return runs.ValueAt(static_cast<Position>(position)); }
	Sci::Position StartRun(Sci::Position position) const noexcept override { return runs.StartRun(static_cast<Position>(position)); }
	Sci::Position EndRun(Sci::Position position) const noexcept override { return runs.EndRun(static_cast<Position>(position)); }
	void SetValueAt(Sci::Position position, int value) override { runs.SetValueAt(static_cast<Position>(position), value); }
	void InsertSpace(Sci::Position position, Sci::Position length) override {
		runs.InsertSpace(static_cast<Position>(position), static_cast<Position>(length));
	}
	Sci::Position Runs() const noexcept override { return runs.Runs(); }
};

template <typename Position>
class DecorationList final : public IDecorationList {
	using NativeDecoration = Decoration<Position>;
	using DecorationView = std::vector<const IDecoration *>;
	DecorationView view;
	void *const state;

	static const DecorationOperations &Operations() noexcept {
		static const DecorationOperations operations{
			[](int indicator, ptrdiff_t length) -> void * {
				auto decoration = std::make_unique<NativeDecoration>(indicator);
				decoration->InsertSpace(0, length);
				return decoration.release();
			},
			[](void *decoration) { delete static_cast<NativeDecoration *>(decoration); },
			[](const void *decoration) { return static_cast<const NativeDecoration *>(decoration)->Empty(); },
			[](void *decoration, ptrdiff_t position, int value, ptrdiff_t length) -> DecorationFilled {
				const auto filled = static_cast<NativeDecoration *>(decoration)->runs.FillRange(
					static_cast<Position>(position), value, static_cast<Position>(length));
				return {filled.position, filled.fillLength, filled.changed};
			},
			[](void *decoration, ptrdiff_t position, ptrdiff_t length) {
				static_cast<NativeDecoration *>(decoration)->InsertSpace(position, length);
			},
			[](void *decoration, ptrdiff_t position, ptrdiff_t length) {
				static_cast<NativeDecoration *>(decoration)->runs.DeleteRange(
					static_cast<Position>(position), static_cast<Position>(length));
			},
			[](const void *decoration, ptrdiff_t position) {
				return static_cast<const NativeDecoration *>(decoration)->ValueAt(position);
			},
			[](const void *decoration, ptrdiff_t position) {
				return static_cast<const NativeDecoration *>(decoration)->StartRun(position);
			},
			[](const void *decoration, ptrdiff_t position) {
				return static_cast<const NativeDecoration *>(decoration)->EndRun(position);
			},
			[](void *sink, const DecorationEntry *entries, size_t count) {
				auto &view = *static_cast<DecorationView *>(sink);
				view.resize(count);
				for (size_t index = 0; index < count; ++index)
					view[index] = static_cast<const NativeDecoration *>(entries[index].decoration);
			},
		};
		return operations;
	}

public:
	DecorationList() : state(notex_decoration_create(&view, &Operations())) {}
	~DecorationList() override { notex_decoration_release(state); }
	const DecorationView &View() const noexcept override { return view; }
	void SetCurrentIndicator(int indicator) noexcept override { notex_decoration_set_indicator(state, indicator); }
	int GetCurrentIndicator() const noexcept override { return notex_decoration_indicator(state); }
	void SetCurrentValue(int value) noexcept override { notex_decoration_set_current_value(state, value); }
	int GetCurrentValue() const noexcept override { return notex_decoration_current_value(state); }
	FillResult<Sci::Position> FillRange(Sci::Position position, int value, Sci::Position length) override {
		const auto result = notex_decoration_fill(state, position, value, length);
		return {result.changed, result.position, result.length};
	}
	void InsertSpace(Sci::Position position, Sci::Position length) override { notex_decoration_insert(state, position, length); }
	void DeleteRange(Sci::Position position, Sci::Position length) override { notex_decoration_delete(state, position, length); }
	void DeleteLexerDecorations() override {
		notex_decoration_delete_lexer(state, static_cast<int>(Scintilla::IndicatorNumbers::Container));
	}
	int AllOnFor(Sci::Position position) const noexcept override {
		return notex_decoration_mask(state, position, static_cast<int>(Scintilla::IndicatorNumbers::Ime));
	}
	int ValueAt(int indicator, Sci::Position position) noexcept override { return notex_decoration_value(state, indicator, position); }
	Sci::Position Start(int indicator, Sci::Position position) noexcept override { return notex_decoration_start(state, indicator, position); }
	Sci::Position End(int indicator, Sci::Position position) noexcept override { return notex_decoration_end(state, indicator, position); }
	bool ClickNotified() const noexcept override { return notex_decoration_clicked(state); }
	void SetClickNotified(bool clicked) noexcept override { notex_decoration_set_clicked(state, clicked); }
};

}

std::unique_ptr<IDecoration> DecorationCreate(bool largeDocument, int indicator) {
	if (largeDocument)
		return std::make_unique<Decoration<Sci::Position>>(indicator);
	return std::make_unique<Decoration<int>>(indicator);
}

std::unique_ptr<IDecorationList> DecorationListCreate(bool largeDocument) {
	if (largeDocument)
		return std::make_unique<DecorationList<Sci::Position>>();
	return std::make_unique<DecorationList<int>>();
}

}
