// Compare line marker handles, ordering and edit ownership with original Scintilla.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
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
#undef SCINTILLATYPES_H
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef CELLBUFFER_H
#undef PERLINE_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/CellBuffer.h"
#include "PerLine.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

class ComparedMarkers {
	Port::LineMarkers port;
	Original::LineMarkers original;
	std::vector<int> handles;
public:
	Sci::Line lines;
	bool allocated = false;

	explicit ComparedMarkers(Sci::Line lines_) : lines(lines_) {}

	template <typename Action>
	void Both(Action action) { action(port); action(original); }

	bool Add(Sci::Line line, int number) {
		const int a = port.AddMark(line, number, lines);
		const int b = original.AddMark(line, number, lines);
		if (a != b)
			return false;
		allocated = true;
		if (a >= 0)
			handles.push_back(a);
		return true;
	}

	bool Delete(Sci::Line line, int number, bool all) {
		return port.DeleteMark(line, number, all) == original.DeleteMark(line, number, all);
	}

	bool Same() const {
		for (Sci::Line line = -1; line <= lines; ++line) {
			if (port.MarkValue(line) != original.MarkValue(line))
				return false;
			for (int member = 0;; ++member) {
				const int handle = port.HandleFromLine(line, member);
				if (handle != original.HandleFromLine(line, member) ||
					port.NumberFromLine(line, member) != original.NumberFromLine(line, member))
					return false;
				if (handle < 0)
					break;
			}
		}
		for (const auto handle : handles) {
			if (port.LineFromHandle(handle) != original.LineFromHandle(handle))
				return false;
		}
		for (const auto start : {Sci::Line(-2), Sci::Line(0), lines / 2, lines}) {
			for (const auto mask : {0, 1, 7, 1 << 20, static_cast<int>(UINT32_C(1) << 31), -1}) {
				if (port.MarkerNext(start, mask) != original.MarkerNext(start, mask))
					return false;
			}
		}
		return true;
	}

	int Handle(uint32_t choice) const {
		return handles.empty() ? -1 : handles[choice % handles.size()];
	}
};

bool Compare() {
	uint32_t random = 0xbb27f198;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 100; ++sample) {
		ComparedMarkers markers(1 + next() % 21);
		for (int step = 0; step < 160; ++step) {
			const int action = static_cast<int>(next() % 16);
			const auto line = static_cast<Sci::Line>(next() % static_cast<uint32_t>(markers.lines));
			const int marker = static_cast<int>(next() % 32);
			switch (action) {
			case 0:
				markers.Both([](auto &store) { store.Init(); });
				markers.allocated = false;
				break;
			case 1: {
				const auto where = static_cast<Sci::Line>(next() % static_cast<uint32_t>(markers.lines + 1));
				markers.Both([&](auto &store) { store.InsertLine(where); });
				++markers.lines;
				break;
			}
			case 2: {
				const Sci::Line count = 1 + next() % 4;
				markers.Both([&](auto &store) { store.InsertLines(line, count); });
				markers.lines += count;
				break;
			}
			case 3:
				if (markers.lines > 1) {
					markers.Both([&](auto &store) { store.RemoveLine(line); });
					--markers.lines;
				}
				break;
			case 4:
				if (markers.allocated && line + 1 < markers.lines)
					markers.Both([&](auto &store) { store.MergeMarkers(line); });
				break;
			case 5:
			case 6:
			case 7: {
				const bool all = next() % 2 != 0;
				if (!markers.Delete(line, action == 5 ? -1 : marker, all))
					return false;
				break;
			}
			case 8: {
				const auto handle = markers.Handle(next());
				markers.Both([&](auto &store) { store.DeleteMarkFromHandle(handle); });
				break;
			}
			default:
				if (!markers.Add(action == 9 ? markers.lines : line, marker))
					return false;
				break;
			}
			if (!markers.Same()) {
				std::fprintf(stderr, "Line marker sample %d, step %d, action %d\n", sample, step, action);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_line_markers_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
