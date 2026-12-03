// Compare grouped undo/redo and action coalescing with the original policy.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "CellBuffer.h"
#include "UndoHistory.h"
#undef SCINTILLATYPES_H
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef CELLBUFFER_H
#undef UNDOHISTORY_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/CellBuffer.h"
#include "../../scintilla/src/UndoHistory.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

class ComparedUndo {
	Port::UndoHistory port;
	Original::UndoHistory original;
public:
	bool Same() {
		if (port.Actions() != original.Actions() || port.Current() != original.Current() ||
			port.SavePoint() != original.SavePoint() || port.DetachPoint() != original.DetachPoint() ||
			port.TentativePoint() != original.TentativePoint() || port.TentativeSteps() != original.TentativeSteps() ||
			port.UndoSequenceDepth() != original.UndoSequenceDepth() ||
			port.AfterUndoSequenceStart() != original.AfterUndoSequenceStart() ||
			port.BeforeReachableSavePoint() != original.BeforeReachableSavePoint() ||
			port.CanUndo() != original.CanUndo() || port.CanRedo() != original.CanRedo() ||
			port.StartUndo() != original.StartUndo() || port.StartRedo() != original.StartRedo())
			return false;
		for (int index = 0; index < port.Actions(); ++index) {
			if (port.Type(index) != original.Type(index) || port.Position(index) != original.Position(index) ||
				port.Length(index) != original.Length(index) || port.Text(index) != original.Text(index))
				return false;
		}
		return true;
	}

	bool Append(int type, Sci::Position pos, std::string_view data, bool mayCoalesce) {
		bool startPort = false;
		bool startOriginal = false;
		const auto size = static_cast<Sci::Position>(data.size());
		const char *a = port.AppendAction(static_cast<Port::ActionType>(type), pos, data.data(), size, startPort, mayCoalesce);
		const char *b = original.AppendAction(static_cast<Original::ActionType>(type), pos, data.data(), size, startOriginal, mayCoalesce);
		return startPort == startOriginal && (data.empty() ? !a && !b :
			std::string_view(a, data.size()) == std::string_view(b, data.size())) && Same();
	}

	void Begin(bool mayCoalesce) { port.BeginUndoAction(mayCoalesce); original.BeginUndoAction(mayCoalesce); }
	void End() { port.EndUndoAction(); original.EndUndoAction(); }
	void Save() { port.SetSavePoint(); original.SetSavePoint(); }
	void TentativeStart() { port.TentativeStart(); original.TentativeStart(); }
	void TentativeCommit() { port.TentativeCommit(); original.TentativeCommit(); }

	bool Replay(bool redo) {
		const int count = redo ? port.StartRedo() : port.StartUndo();
		if (count != (redo ? original.StartRedo() : original.StartUndo()))
			return false;
		for (int step = 0; step < count; ++step) {
			const auto a = redo ? port.GetRedoStep() : port.GetUndoStep();
			const auto b = redo ? original.GetRedoStep() : original.GetUndoStep();
			if (static_cast<int>(a.at) != static_cast<int>(b.at) || a.mayCoalesce != b.mayCoalesce ||
				a.position != b.position || a.lenData != b.lenData)
				return false;
			if (a.lenData && std::string_view(a.data, a.lenData) != std::string_view(b.data, b.lenData))
				return false;
			if (redo) {
				port.CompletedRedoStep();
				original.CompletedRedoStep();
			} else {
				port.CompletedUndoStep();
				original.CompletedUndoStep();
			}
		}
		return Same();
	}
};

bool Compare() {
	ComparedUndo typed;
	if (!typed.Append(0, 300, "A", true) || !typed.Append(2, 9, {}, true) || !typed.Append(0, 301, "B", true) ||
		!typed.Append(0, 302, "\xce\xbb", true) || !typed.Append(1, 303, "B", true) ||
		!typed.Append(1, 301, "\xce\xbb", true) || !typed.Append(1, 301, "X", true) ||
		!typed.Append(1, 301, "long", true))
		return false;
	typed.Save();
	if (!typed.Replay(false) || !typed.Replay(false) || !typed.Append(0, 100'000, "detached", true))
		return false;
	typed.TentativeStart();
	if (!typed.Append(0, 100'008, "IME", true) || !typed.Append(0, 100'011, "!", true) || !typed.Replay(false))
		return false;
	typed.TentativeCommit();
	if (!typed.Same())
		return false;

	uint32_t random = 0x95b73823;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	const std::string values[] = {"a", "xy", "two", "\xce\xbb", std::string("a\0b", 3), std::string(400, 'q')};
	for (int sample = 0; sample < 100; ++sample) {
		ComparedUndo current;
		for (int step = 0; step < 128; ++step) {
			const auto option = next() % 13;
			bool same = true;
			if (option == 0) {
				current.Save();
				same = current.Same();
			} else if (option <= 3) {
				same = current.Replay(option == 3);
			} else if (option == 4) {
				current.Begin(next() % 2 != 0);
				same = current.Append(0, next() % 1000, "group", false);
				current.Begin(false);
				same = same && current.Append(1, next() % 1000, "x", false);
				current.End();
				same = same && current.Append(2, next() % 1000, {}, true);
				current.End();
				same = same && current.Same();
			} else {
				const int type = static_cast<int>(next() % 3);
				const auto &text = values[next() % (sizeof(values) / sizeof(values[0]))];
				same = current.Append(type, next() % 70'000,
					type == 2 ? std::string_view{} : std::string_view(text), next() % 2 != 0);
			}
			if (!same) {
				std::fprintf(stderr, "Undo history sample %d, step %d, operation %u\n", sample, step, option);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_undo_policy_reference() noexcept {
	try {
		return Compare();
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Undo policy reference: %s\n", error.what());
		return false;
	}
}
