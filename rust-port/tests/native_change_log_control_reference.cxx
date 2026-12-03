// Compare sparse change history across original edit, save, undo, and redo traces.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "SparseVector.h"
#include "ChangeHistory.h"
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef RUNSTYLES_H
#undef SPARSEVECTOR_H
#undef CHANGEHISTORY_H
#define Scintilla NotexChangeLogControlOriginal
#undef DEBUGGING_H
#include "../../scintilla/src/Debugging.h"
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/RunStyles.h"
#include "../../scintilla/src/SparseVector.h"
#include "../../scintilla/src/ChangeHistory.h"
#undef Scintilla

namespace NotexChangeLogControlOriginal::Internal::Platform{void Assert(const char*,const char*,int)noexcept{std::abort();}}
#ifdef NOTEX_CHANGELOG_STANDALONE
namespace Scintilla::Internal::Platform{void Assert(const char*,const char*,int)noexcept{std::abort();}}
#endif

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexChangeLogControlOriginal::Internal;
size_t comparedOperations=0;

struct Action {
	bool insertion;
	Sci::Position pos;
	Sci::Position len;
};

class ComparedHistory {
	Port::ChangeHistory port;
	Original::ChangeHistory original;

public:
	explicit ComparedHistory(Sci::Position length) : port(length), original(length) {}

	template <typename Operation>
	bool Both(Operation operation, const char *phase, int index) {
		operation(port);
		operation(original);
		port.Check();
		original.Check();
		if (Same()) {
			++comparedOperations;
			return true;
		}
		std::fprintf(stderr, "Change history %s at step %d\n", phase, index);
		return false;
	}

	bool Same() const {
		const Sci::Position length = port.Length();
		if (original.Length() != length || port.DeletionCount(0, length) != original.DeletionCount(0, length))
			return false;
		for (Sci::Position pos = 0; pos <= length; ++pos) {
			if (port.EditionAt(pos) != original.EditionAt(pos) ||
				port.EditionEndRun(pos) != original.EditionEndRun(pos) ||
				port.EditionDeletesAt(pos) != original.EditionDeletesAt(pos) ||
				port.EditionNextDelete(pos) != original.EditionNextDelete(pos) ||
				port.DeletionCount(pos, 0) != original.DeletionCount(pos, 0)) {
				std::fprintf(stderr, "Change history differs at document byte %td\n", pos);
				return false;
			}
			const auto a = port.DeletionsAt(pos);
			const auto b = original.DeletionsAt(pos);
			if (a.size() != b.size() || !std::equal(a.begin(), a.end(), b.begin(), [](auto first, auto second) {
				return first.edition == second.edition && first.count == second.count;
			}))
				return false;
		}
		return true;
	}

	Sci::Position Length() const noexcept { return port.Length(); }

	bool Apply(Action action, bool saved, bool detached, int index) {
		return Both([&](auto &history) {
			if (action.insertion)
				history.Insert(action.pos, action.len, true, saved);
			else
				history.DeleteRangeSavingHistory(action.pos, action.len, saved, detached);
		}, "edit or redo", index);
	}

	bool Undo(Action action, bool reverting, bool detached, int index) {
		return Both([&](auto &history) {
			if (reverting)
				history.StartReversion();
			if (action.insertion)
				history.DeleteRange(action.pos, action.len, reverting && !detached);
			else
				history.UndoDeleteStep(action.pos, action.len, detached);
		}, "undo", index);
	}
};

bool Compare() {
	ComparedHistory overlap(12);
	const Action adjacent[] = {{false, 3, 2}, {false, 4, 2}, {false, 5, 2}, {false, 1, 2},
		{true, 1, 1}, {false, 2, 2}, {true, 2, 1}};
	for (int index = 0; index < 7; ++index) {
		if (!overlap.Apply(adjacent[index], false, false, index))
			return false;
	}
	for (int index = 6; index >= 0; --index) {
		if (!overlap.Undo(adjacent[index], false, false, index))
			return false;
	}

	uint32_t random = 0xb57e993a;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	constexpr int savePoint = 12;
	constexpr int steps = 24;
	for (int sample = 0; sample < 128; ++sample) {
		ComparedHistory compared(sample % 17);
		if (!compared.Both([&](auto &history) {
			history.Insert(0, 2, false, true);
			history.SetEpoch(-1 - sample % 3);
			history.EditionCreateHistory(0, 1);
			history.EditionCreateHistory(1, 0);
		}, "historical editions", sample))
			return false;
		const auto makeAction = [&] {
			const auto length = compared.Length();
			if (length == 0 || next() % 2 != 0) {
				const auto pos = static_cast<Sci::Position>(next() % static_cast<uint32_t>(length + 1));
				return Action{true, pos, static_cast<Sci::Position>(1 + next() % 7)};
			}
			const auto pos = static_cast<Sci::Position>(next() % static_cast<uint32_t>(length));
			return Action{false, pos, std::min(length - pos, static_cast<Sci::Position>(1 + next() % 8))};
		};
		std::vector<Action> actions;
		for (int index = 0; index < steps; ++index) {
			if (index == savePoint && !compared.Both([](auto &history) { history.SetSavePoint(); }, "save", index))
				return false;
			actions.push_back(makeAction());
			if (!compared.Apply(actions.back(), false, false, index))
				return false;
		}
		for (int index = steps - 1; index >= 0; --index) {
			if (!compared.Undo(actions[index], index < savePoint, false, index))
				return false;
		}
		for (int index = 0; index < steps; ++index) {
			if (!compared.Apply(actions[index], index < savePoint, false, index))
				return false;
			if (index == savePoint && !compared.Both([](auto &history) { history.EndReversion(); }, "redo saved state", index))
				return false;
		}
		for (int index = steps - 1; index >= savePoint - 4; --index) {
			if (!compared.Undo(actions[index], index < savePoint, false, index))
				return false;
		}
		std::vector<Action> detached;
		for (int index = 0; index < 8; ++index) {
			detached.push_back(makeAction());
			if (!compared.Apply(detached.back(), false, true, index))
				return false;
		}
		for (int index = 7; index >= 0; --index) {
			if (!compared.Undo(detached[index], false, true, index))
				return false;
		}
	}
	return true;
}

}

extern "C" bool notex_compare_change_log_control_reference() noexcept {
	try {
		const bool result=Compare();
		if(result)std::printf("Full ChangeHistory original differential passed: %zu edit/save/undo/redo operations\n",comparedOperations);
		return result;
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Change history reference: %s\n", error.what());
		return false;
	}
}
#define Scintilla NotexChangeLogControlOriginal
#include "../../scintilla/src/ChangeHistory.cxx"
#include "../../scintilla/src/RunStyles.cxx"
#undef Scintilla
