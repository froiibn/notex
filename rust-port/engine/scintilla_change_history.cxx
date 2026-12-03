// Scintilla source code edit control
/** @file scintilla_change_history.cxx
 ** Native sparse storage and ABI for Rust document history.
 **/
// Copyright 2022 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

#include <cstddef>
#include <cstdlib>
#include <cstdint>
#include <cassert>

#include <stdexcept>
#include <utility>
#include <vector>
#include <set>
#include <algorithm>
#include <memory>

#include "ScintillaTypes.h"

#include "Debugging.h"

#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "SparseVector.h"
#include "ChangeHistory.h"
#include "scintilla_ffi_exceptions.h"

namespace Scintilla::Internal {

namespace {

struct HistoryEditions {
	EditionCount *data;
	size_t size;
	bool present;
};

struct HistorySpan {
	Sci::Position start;
	Sci::Position length;
	int edition;
	int count;
	bool insertion;
};

using Position = Sci::Position;
using ReadPosition = Position (*)(void *, Position) noexcept;
using EditRange = bool (*)(void *, Position, Position) noexcept;
using MarkDeletion = bool (*)(void *, Position, EditionCount) noexcept;

struct LogOperations {
	Position (*length)(void *) noexcept;
	int (*editionAt)(void *, Position) noexcept;
	ReadPosition runEnd;
	ReadPosition nextDeletion;
	HistoryEditions (*editionsAt)(void *, Position) noexcept;
	EditRange insertSpace;
	EditRange deleteRange;
	bool (*fillRun)(void *, Position, Position, int) noexcept;
	MarkDeletion pushDeletion;
	MarkDeletion prependDeletion;
	bool (*clearDeletion)(void *, Position) noexcept;
	EditRange moveDeletion;
	void (*popDeletions)(void *, Position, int, int) noexcept;
	bool (*stackAddStep)(void *) noexcept;
	bool (*stackPushInsertion)(void *, Position, Position, int) noexcept;
	MarkDeletion stackPushDeletion;
	int (*stackPopStep)(void *) noexcept;
	HistorySpan (*stackPopSpan)(void *, int) noexcept;
	void (*stackSavePoint)(void *) noexcept;
};

struct HistoryLog {
	void *context;
	const LogOperations *ops;
};

extern "C" {
bool notex_change_log_save_range(const HistoryLog *log, Position pos, Position len) noexcept;
bool notex_change_log_collapse_range(const HistoryLog *log, Position pos, Position len) noexcept;
bool notex_change_log_pop_deletion(const HistoryLog *log, Position pos, Position len) noexcept;
bool notex_change_log_save_point(const HistoryLog *log) noexcept;
size_t notex_change_log_deletion_count(const HistoryLog *log, Position pos, Position len) noexcept;
bool notex_change_history_insert(const HistoryLog *log, const HistoryLog *reversion,
	Position pos, Position len, bool collect, bool beforeSave) noexcept;
bool notex_change_history_delete(const HistoryLog *log, const HistoryLog *reversion,
	Position pos, Position len, bool reverting) noexcept;
bool notex_change_history_delete_saving_history(const HistoryLog *log, const HistoryLog *reversion,
	Position pos, Position len, bool beforeSave, bool detached) noexcept;
bool notex_change_history_undo_delete(const HistoryLog *log, const HistoryLog *reversion,
	Position pos, Position len, bool detached) noexcept;
bool notex_change_history_create_edition(const HistoryLog *log, Position pos, Position len, int epoch) noexcept;
int notex_change_history_edition_at(const HistoryLog *log, const HistoryLog *reversion, Position pos) noexcept;
Position notex_change_history_run_end(const HistoryLog *log, const HistoryLog *reversion, Position pos) noexcept;
unsigned int notex_change_history_deletion_mask(const HistoryLog *log, const HistoryLog *reversion, Position pos) noexcept;
Position notex_change_history_next_deletion(const HistoryLog *log, const HistoryLog *reversion, Position pos) noexcept;
}

void EditionSetPop(EditionSet &set) noexcept;

struct LogContext {
	ChangeLog *log;
	std::exception_ptr *failure;
};

ChangeLog &ReadLog(void *state) noexcept {
	return *static_cast<LogContext *>(state)->log;
}

template <typename Action>
bool EditLog(void *state, Action action) noexcept {
	auto &context = *static_cast<LogContext *>(state);
	return GuardEngineCallback(*context.failure, false, [&] {
		action(*context.log);
		return true;
	});
}

constexpr LogOperations logOperations{
	[](void *state) noexcept { return ReadLog(state).Length(); },
	[](void *state, Position pos) noexcept { return ReadLog(state).insertEdition.ValueAt(pos); },
	[](void *state, Position pos) noexcept { return ReadLog(state).insertEdition.EndRun(pos); },
	[](void *state, Position pos) noexcept { return ReadLog(state).deleteEdition.PositionNext(pos); },
	[](void *state, Position pos) noexcept -> HistoryEditions {
		const auto &editions = ReadLog(state).deleteEdition.ValueAt(pos);
		return editions ? HistoryEditions{editions->data(), editions->size(), true} : HistoryEditions{};
	},
	[](void *state, Position pos, Position len) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.InsertSpace(pos, len); });
	},
	[](void *state, Position pos, Position len) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.DeleteRange(pos, len); });
	},
	[](void *state, Position pos, Position len, int edition) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.Insert(pos, len, edition); });
	},
	[](void *state, Position pos, EditionCount edition) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.PushDeletionAt(pos, edition); });
	},
	[](void *state, Position pos, EditionCount edition) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.InsertFrontDeletionAt(pos, edition); });
	},
	[](void *state, Position pos) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.deleteEdition.SetValueAt(pos, EditionSetOwned{}); });
	},
	[](void *state, Position from, Position to) noexcept {
		return EditLog(state, [&](ChangeLog &log) {
			log.deleteEdition.SetValueAt(to, log.deleteEdition.Extract(from));
		});
	},
	[](void *state, Position pos, int count, int edition) noexcept {
		const auto &editions = ReadLog(state).deleteEdition.ValueAt(pos);
		assert(editions && (edition == changeOriginal || editions->back().edition == edition));
		(void)edition;
		for (int index = 0; index < count; ++index)
			EditionSetPop(*editions);
	},
	[](void *state) noexcept {
		return EditLog(state, [](ChangeLog &log) { log.changeStack.AddStep(); });
	},
	[](void *state, Position pos, Position len, int edition) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.changeStack.PushInsertion(pos, len, edition); });
	},
	[](void *state, Position pos, EditionCount edition) noexcept {
		return EditLog(state, [&](ChangeLog &log) { log.changeStack.PushDeletion(pos, edition); });
	},
	[](void *state) noexcept { return ReadLog(state).changeStack.PopStep(); },
	[](void *state, int count) noexcept -> HistorySpan {
		const ChangeSpan span = ReadLog(state).changeStack.PopSpan(count);
		return {span.start, span.length, span.edition, span.count, span.direction == ChangeSpan::Direction::insertion};
	},
	[](void *state) noexcept { ReadLog(state).changeStack.SetSavePoint(); },
};

class HistoryAccess {
	std::exception_ptr failure;
	LogContext primaryContext;
	LogContext reversionContext;
	const HistoryLog primary{&primaryContext, &logOperations};
	const HistoryLog reversion{&reversionContext, &logOperations};

public:
	// Const callers only invoke Rust queries through the shared callback table.
	explicit HistoryAccess(const ChangeLog &first, const ChangeLog *second = nullptr) noexcept :
		primaryContext{const_cast<ChangeLog *>(&first), &failure},
		reversionContext{const_cast<ChangeLog *>(second), &failure} {}

	const HistoryLog *Primary() const noexcept { return &primary; }
	const HistoryLog *Reversion() const noexcept { return reversionContext.log ? &reversion : nullptr; }

	void Finish(bool complete) {
		if (!complete)
			std::rethrow_exception(failure);
	}
};

}

void ChangeStack::Clear() noexcept {
	steps.clear();
	changes.clear();
}

void ChangeStack::AddStep() {
	steps.push_back(0);
}

namespace {

constexpr bool InsertionSpanSameDeletion(const ChangeSpan &is, Sci::Position positionDeletion, int edition) {
	// Equal except for count
	return
		is.direction == ChangeSpan::Direction::deletion &&
		is.start == positionDeletion &&
		is.length == 0 &&
		is.edition == edition;
}

}

void ChangeStack::PushDeletion(Sci::Position positionDeletion, const EditionCount &ec) {
	steps.back() += ec.count;
	if (changes.empty() || !InsertionSpanSameDeletion(changes.back(), positionDeletion, ec.edition)) {
		changes.push_back({ positionDeletion, 0, ec.edition, ec.count, ChangeSpan::Direction::deletion });
	} else {
		changes.back().count += ec.count;
	}
}

void ChangeStack::PushInsertion(Sci::Position positionInsertion, Sci::Position length, int edition) {
	steps.back()++;
	changes.push_back({ positionInsertion, length, edition, 1, ChangeSpan::Direction::insertion });
}

int ChangeStack::PopStep() noexcept {
	const int spans = steps.back();
	steps.pop_back();
	return spans;
}

ChangeSpan ChangeStack::PopSpan(int maxSteps) noexcept {
	ChangeSpan span = changes.back();
	const int remove = std::min(maxSteps, span.count);
	if (span.count == remove) {
		changes.pop_back();
	} else {
		changes.back().count -= remove;
		span.count = remove;
	}
	return span;
}

void ChangeStack::SetSavePoint() noexcept {
	// Switch changeUnsaved to changeSaved
	for (ChangeSpan &x : changes) {
		if (x.edition == changeModified) {
			x.edition = changeSaved;
		}
	}
}

void ChangeStack::Check() const noexcept {
#ifdef _DEBUG
	// Ensure count in steps same as insertions;
	int sizeSteps = 0;
	for (const int c : steps) {
		sizeSteps += c;
	}
	int sizeInsertions = 0;
	for (const ChangeSpan &is: changes) {
		sizeInsertions += is.count;
	}
	assert(sizeSteps == sizeInsertions);
#endif
}

void ChangeLog::Clear(Sci::Position length) {
	changeStack.Clear();
	insertEdition.DeleteAll();
	deleteEdition.DeleteAll();
	InsertSpace(0, length);
}

void ChangeLog::InsertSpace(Sci::Position position, Sci::Position insertLength) {
	assert(insertEdition.Length() == deleteEdition.Length());
	insertEdition.InsertSpace(position, insertLength);
	deleteEdition.InsertSpace(position, insertLength);
}

void ChangeLog::DeleteRange(Sci::Position position, Sci::Position deleteLength) {
	insertEdition.DeleteRange(position, deleteLength);
	const EditionSetOwned &editions = deleteEdition.ValueAt(position);
	if (editions) {
		const EditionSet savedEditions = *editions;
		deleteEdition.DeleteRange(position, deleteLength);
		EditionSetOwned reset = std::make_unique<EditionSet>(savedEditions);
		deleteEdition.SetValueAt(position, std::move(reset));
	} else {
		deleteEdition.DeleteRange(position, deleteLength);
	}
	assert(insertEdition.Length() == deleteEdition.Length());
}

void ChangeLog::Insert(Sci::Position start, Sci::Position length, int edition) {
	insertEdition.FillRange(start, edition, length);
}

void ChangeLog::CollapseRange(Sci::Position position, Sci::Position deleteLength) {
	HistoryAccess access(*this);
	access.Finish(notex_change_log_collapse_range(access.Primary(), position, deleteLength));
}

namespace {

// EditionSets have repeat counts on items so push and pop may just
// manipulate the count field or may push/pop items.

void EditionSetPush(EditionSet &set, EditionCount ec) {
	if (set.empty() || (set.back().edition != ec.edition)) {
		set.push_back(ec);
	} else {
		set.back().count += ec.count;
	}
}

void EditionSetPop(EditionSet &set) noexcept {
	if (set.back().count == 1) {
		set.pop_back();
	} else {
		set.back().count--;
	}
}

}

void ChangeLog::PushDeletionAt(Sci::Position position, EditionCount ec) {
	if (!deleteEdition.ValueAt(position)) {
		deleteEdition.SetValueAt(position, std::make_unique<EditionSet>());
	}
	EditionSetPush(*deleteEdition.ValueAt(position), ec);
}

void ChangeLog::InsertFrontDeletionAt(Sci::Position position, EditionCount ec) {
	if (!deleteEdition.ValueAt(position)) {
		deleteEdition.SetValueAt(position, std::make_unique<EditionSet>());
	}
	const EditionSetOwned &editions = deleteEdition.ValueAt(position);
	editions->insert(editions->begin(), ec);
}

void ChangeLog::SaveRange(Sci::Position position, Sci::Position length) {
	HistoryAccess access(*this);
	access.Finish(notex_change_log_save_range(access.Primary(), position, length));
}

void ChangeLog::PopDeletion(Sci::Position position, Sci::Position deleteLength) {
	HistoryAccess access(*this);
	access.Finish(notex_change_log_pop_deletion(access.Primary(), position, deleteLength));
}

void ChangeLog::SaveHistoryForDelete(Sci::Position position, Sci::Position deleteLength) {
	assert(position >= 0);
	assert(deleteLength >= 0);
	assert(position + deleteLength <= Length());
	SaveRange(position, deleteLength);
	CollapseRange(position, deleteLength);
}

void ChangeLog::DeleteRangeSavingHistory(Sci::Position position, Sci::Position deleteLength) {
	SaveHistoryForDelete(position, deleteLength);
	DeleteRange(position, deleteLength);
}

void ChangeLog::SetSavePoint() {
	HistoryAccess access(*this);
	access.Finish(notex_change_log_save_point(access.Primary()));
}

Sci::Position ChangeLog::Length() const noexcept {
	return insertEdition.Length();
}

size_t ChangeLog::DeletionCount(Sci::Position start, Sci::Position length) const noexcept {
	const HistoryAccess access(*this);
	return notex_change_log_deletion_count(access.Primary(), start, length);
}

void ChangeLog::Check() const noexcept {
	assert(insertEdition.Length() == deleteEdition.Length());
	changeStack.Check();
}

ChangeHistory::ChangeHistory(Sci::Position length) {
	changeLog.Clear(length);
}

void ChangeHistory::Insert(Sci::Position position, Sci::Position insertLength, bool collectingUndo, bool beforeSave) {
	Check();
	HistoryAccess access(changeLog, changeLogReversions.get());
	access.Finish(notex_change_history_insert(access.Primary(), access.Reversion(), position,
		insertLength, collectingUndo, beforeSave));
	Check();
}

void ChangeHistory::DeleteRange(Sci::Position position, Sci::Position deleteLength, bool reverting) {
	Check();
	assert(DeletionCount(position, deleteLength-1) == 0);
	HistoryAccess access(changeLog, changeLogReversions.get());
	access.Finish(notex_change_history_delete(access.Primary(), access.Reversion(), position, deleteLength, reverting));
	Check();
}

void ChangeHistory::DeleteRangeSavingHistory(Sci::Position position, Sci::Position deleteLength, bool beforeSave, bool isDetached) {
	assert(position >= 0 && deleteLength >= 0 && position + deleteLength <= Length());
	HistoryAccess access(changeLog, changeLogReversions.get());
	access.Finish(notex_change_history_delete_saving_history(access.Primary(), access.Reversion(),
		position, deleteLength, beforeSave, isDetached));
	Check();
}

void ChangeHistory::StartReversion() {
	if (!changeLogReversions) {
		changeLogReversions = std::make_unique<ChangeLog>();
		changeLogReversions->Clear(changeLog.Length());
	}
	Check();
}

void ChangeHistory::EndReversion() noexcept {
	changeLogReversions.reset();
	Check();
}

void ChangeHistory::SetSavePoint() {
	changeLog.SetSavePoint();
	EndReversion();
}

void ChangeHistory::UndoDeleteStep(Sci::Position position, Sci::Position deleteLength, bool isDetached) {
	Check();
	HistoryAccess access(changeLog, changeLogReversions.get());
	access.Finish(notex_change_history_undo_delete(access.Primary(), access.Reversion(), position, deleteLength, isDetached));
	Check();
}

Sci::Position ChangeHistory::Length() const noexcept {
	return changeLog.Length();
}

void ChangeHistory::SetEpoch(int epoch) noexcept {
	historicEpoch = epoch;
}

void ChangeHistory::EditionCreateHistory(Sci::Position start, Sci::Position length) {
	HistoryAccess access(changeLog);
	access.Finish(notex_change_history_create_edition(access.Primary(), start, length, historicEpoch));
}

// Editions:
// <0 History
// 0 Original unchanged
// 1 Reverted to origin
// 2 Saved
// 3 Unsaved
// 4 Reverted to change
int ChangeHistory::EditionAt(Sci::Position pos) const noexcept {
	const HistoryAccess access(changeLog, changeLogReversions.get());
	return notex_change_history_edition_at(access.Primary(), access.Reversion(), pos);
}

Sci::Position ChangeHistory::EditionEndRun(Sci::Position pos) const noexcept {
	assert(!changeLogReversions || changeLogReversions->Length() == changeLog.Length());
	const HistoryAccess access(changeLog, changeLogReversions.get());
	return notex_change_history_run_end(access.Primary(), access.Reversion(), pos);
}

// Produce a 4-bit value from the deletions at a position
unsigned int ChangeHistory::EditionDeletesAt(Sci::Position pos) const noexcept {
	const HistoryAccess access(changeLog, changeLogReversions.get());
	return notex_change_history_deletion_mask(access.Primary(), access.Reversion(), pos);
}

Sci::Position ChangeHistory::EditionNextDelete(Sci::Position pos) const noexcept {
	const HistoryAccess access(changeLog, changeLogReversions.get());
	return notex_change_history_next_deletion(access.Primary(), access.Reversion(), pos);
}

size_t ChangeHistory::DeletionCount(Sci::Position start, Sci::Position length) const noexcept {
	return changeLog.DeletionCount(start, length);
}

EditionSet ChangeHistory::DeletionsAt(Sci::Position pos) const {
	const EditionSetOwned &editions = changeLog.deleteEdition.ValueAt(pos);
	if (editions) {
		return *editions;
	}
	return {};
}

void ChangeHistory::Check() noexcept {
	changeLog.Check();
	if (changeLogReversions) {
		changeLogReversions->Check();
		assert(changeLogReversions->Length() == changeLog.Length());
	}
}

}
