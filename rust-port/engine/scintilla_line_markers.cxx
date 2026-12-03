// Scintilla marker storage ABI and ownership for Rust line edit policy.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <forward_list>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "CellBuffer.h"
#include "PerLine.h"
#include "scintilla_ffi_exceptions.h"

namespace Scintilla::Internal {
namespace {

using Line = Sci::Line;
using MarkerStorage = SplitVector<std::unique_ptr<MarkerHandleSet>>;
using EditSlot = bool (*)(void *, Line) noexcept;

struct MarkerOperations {
	Line (*length)(void *) noexcept;
	bool (*insertSlots)(void *, Line, Line) noexcept;
	EditSlot removeSlot;
	EditSlot present;
	EditSlot mergeSlots;
	bool (*insertMarker)(void *, Line, int, int) noexcept;
	void (*resetSlot)(void *, Line) noexcept;
	bool (*removeNumber)(void *, Line, int, bool, bool *) noexcept;
	Line (*findHandle)(void *, int) noexcept;
	bool (*removeHandle)(void *, Line, int) noexcept;
};

struct MarkerRequest {
	void *context;
	const MarkerOperations *operations;
};

extern "C" {
bool notex_line_markers_insert(const MarkerRequest *request, Line line, Line count) noexcept;
bool notex_line_markers_merge(const MarkerRequest *request, Line line) noexcept;
bool notex_line_markers_remove_line(const MarkerRequest *request, Line line) noexcept;
int notex_line_markers_add(const MarkerRequest *request, int *current, Line line, int number, Line lines) noexcept;
bool notex_line_markers_delete(const MarkerRequest *request, Line line, int number, bool all, bool *changed) noexcept;
bool notex_line_markers_delete_handle(const MarkerRequest *request, int handle) noexcept;
}

struct Context {
	MarkerStorage &slots;
	LineMarkers &owner;
	std::exception_ptr failure;
};

Context &GetContext(void *context) noexcept { return *static_cast<Context *>(context); }

template <typename Action>
bool Edit(void *state, Action action) noexcept {
	auto &context = GetContext(state);
	return GuardEngineCallback(context.failure, false, [&] {
		action(context.slots);
		return true;
	});
}

constexpr MarkerOperations operations{
	[](void *state) noexcept { return GetContext(state).slots.Length(); },
	[](void *state, Line line, Line count) noexcept {
		return Edit(state, [&](MarkerStorage &slots) { slots.InsertEmpty(line, count); });
	},
	[](void *state, Line line) noexcept {
		return Edit(state, [&](MarkerStorage &slots) { slots.Delete(line); });
	},
	[](void *state, Line line) noexcept { return static_cast<bool>(GetContext(state).slots[line]); },
	[](void *state, Line line) noexcept {
		return Edit(state, [&](MarkerStorage &slots) {
			if (!slots[line])
				slots[line] = std::make_unique<MarkerHandleSet>();
			slots[line]->CombineWith(slots[line + 1].get());
			slots[line + 1].reset();
		});
	},
	[](void *state, Line line, int handle, int marker) noexcept {
		return Edit(state, [&](MarkerStorage &slots) {
			if (!slots[line])
				slots[line] = std::make_unique<MarkerHandleSet>();
			slots[line]->InsertHandle(handle, marker);
		});
	},
	[](void *state, Line line) noexcept { GetContext(state).slots[line].reset(); },
	[](void *state, Line line, int number, bool all, bool *changed) noexcept {
		return Edit(state, [&](MarkerStorage &slots) {
			*changed = slots[line]->RemoveNumber(number, all);
			if (slots[line]->Empty())
				slots[line].reset();
		});
	},
	[](void *state, int handle) noexcept { return GetContext(state).owner.LineFromHandle(handle); },
	[](void *state, Line line, int handle) noexcept {
		return Edit(state, [&](MarkerStorage &slots) {
			slots[line]->RemoveHandle(handle);
			if (slots[line]->Empty())
				slots[line].reset();
		});
	},
};

class Access {
	Context context;
	const MarkerRequest request{&context, &operations};
public:
	Access(MarkerStorage &slots, LineMarkers &owner) noexcept : context{slots, owner, {}} {}
	const MarkerRequest *Request() const noexcept { return &request; }
	void Finish() {
		if (context.failure)
			std::rethrow_exception(context.failure);
	}
};

}

void LineMarkers::InsertLine(Line line) {
	InsertLines(line, 1);
}

void LineMarkers::InsertLines(Line line, Line lines) {
	Access access(markers, *this);
	notex_line_markers_insert(access.Request(), line, lines);
	access.Finish();
}

void LineMarkers::RemoveLine(Line line) {
	Access access(markers, *this);
	notex_line_markers_remove_line(access.Request(), line);
	access.Finish();
}

void LineMarkers::MergeMarkers(Line line) {
	Access access(markers, *this);
	notex_line_markers_merge(access.Request(), line);
	access.Finish();
}

int LineMarkers::AddMark(Line line, int markerNum, Line lines) {
	Access access(markers, *this);
	const int handle = notex_line_markers_add(access.Request(), &handleCurrent, line, markerNum, lines);
	access.Finish();
	return handle;
}

bool LineMarkers::DeleteMark(Line line, int markerNum, bool all) {
	Access access(markers, *this);
	bool changed = false;
	notex_line_markers_delete(access.Request(), line, markerNum, all, &changed);
	access.Finish();
	return changed;
}

void LineMarkers::DeleteMarkFromHandle(int markerHandle) {
	Access access(markers, *this);
	notex_line_markers_delete_handle(access.Request(), markerHandle);
	access.Finish();
}

}
