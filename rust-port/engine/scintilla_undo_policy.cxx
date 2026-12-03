// Native action and scrap storage for the Rust Scintilla undo grouping policy.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cassert>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"

namespace Scintilla::Internal {
enum class ActionType : unsigned char;
struct Action;
}

#include "UndoHistory.h"

namespace Scintilla::Internal {
namespace {

struct UndoState {
	int current;
	int savePoint;
	int tentative;
	int depth;
	int detach;
	bool detached;
};

struct Incoming {
	Sci::Position position;
	Sci::Position length;
	uint8_t kind;
	bool coalesces;
};

struct AppendPlan {
	int savePoint;
	int detach;
	bool detached;
	bool startSequence;
	bool mayCoalesce;
};

struct ActionFlags {
	uint8_t kind;
	bool coalesces;
};

struct HistoryActions {
	const void *context;
	ActionFlags (*flags)(const void *, int) noexcept;
	Sci::Position (*position)(const void *, int) noexcept;
	Sci::Position (*length)(const void *, int) noexcept;
};

extern "C" {
AppendPlan notex_undo_plan_append(const UndoState *state, const Incoming *incoming, const HistoryActions *actions) noexcept;
int notex_undo_group_start(int current, const HistoryActions *actions) noexcept;
int notex_redo_group_start(int current, int count, const HistoryActions *actions) noexcept;
}

HistoryActions History(const UndoActions &actions) noexcept {
	return {
		&actions,
		[](const void *context, int index) noexcept -> ActionFlags {
			const auto action = static_cast<const UndoActions *>(context)->types[index];
			return {static_cast<uint8_t>(action.at), action.mayCoalesce};
		},
		[](const void *context, int index) noexcept {
			return static_cast<const UndoActions *>(context)->Position(index);
		},
		[](const void *context, int index) noexcept {
			return static_cast<const UndoActions *>(context)->Length(index);
		},
	};
}

}

const char *UndoHistory::AppendAction(ActionType type, Sci::Position position, const char *data,
	Sci::Position length, bool &startSequence, bool mayCoalesce) {
	const UndoState state{currentAction, savePoint, tentativePoint, undoSequenceDepth,
		detach.value_or(-1), detach.has_value()};
	const Incoming incoming{position, length, static_cast<uint8_t>(type), mayCoalesce};
	const HistoryActions history = History(actions);
	const AppendPlan plan = notex_undo_plan_append(&state, &incoming, &history);
	savePoint = plan.savePoint;
	detach = plan.detached ? std::optional<int>(plan.detach) : std::nullopt;
	startSequence = plan.startSequence;
	if (currentAction > 0 && startSequence)
		actions.types[PreviousAction()].mayCoalesce = false;
	const char *saved = length ? scraps->Push(data, length) : nullptr;
	if (currentAction >= actions.SSize())
		actions.PushBack();
	else
		actions.Truncate(currentAction + 1);
	actions.Create(currentAction, type, position, length, plan.mayCoalesce);
	++currentAction;
	return saved;
}

int UndoHistory::StartUndo() const noexcept {
	assert(currentAction >= 0);
	const HistoryActions history = History(actions);
	return notex_undo_group_start(currentAction, &history);
}

int UndoHistory::StartRedo() const noexcept {
	const HistoryActions history = History(actions);
	return notex_redo_group_start(currentAction, Actions(), &history);
}

}
