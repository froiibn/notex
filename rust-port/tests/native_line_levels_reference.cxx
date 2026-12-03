// Compare fold-level parent and custom tab-stop policy with original Scintilla.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <forward_list>
#include <limits>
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

bool Compare() {
	uint32_t random = 0x4d131dda;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	constexpr int foldBase = 0x400;
	constexpr int header = 0x2000;
	constexpr int whitespace = 0x1000;
	constexpr int minInt = std::numeric_limits<int>::min();
	constexpr int maxInt = std::numeric_limits<int>::max();
	constexpr int samples[] = {minInt, -10, -1, 0, 1, 8, 19, 32, 70, maxInt};
	for (int sample = 0; sample < 100; ++sample) {
		Port::LineLevels levels;
		Original::LineLevels before;
		Port::LineTabstops tabs;
		Original::LineTabstops originalTabs;
		Sci::Line lines = static_cast<Sci::Line>(1 + next() % 32);
		for (int step = 0; step < 100; ++step) {
			const auto line = static_cast<Sci::Line>(next() % static_cast<uint32_t>(lines));
			const auto action = next() % 16;
			switch (action) {
			case 0:
				levels.Init();
				before.Init();
				tabs.Init();
				originalTabs.Init();
				break;
			case 1:
				levels.InsertLine(line);
				before.InsertLine(line);
				tabs.InsertLine(line);
				originalTabs.InsertLine(line);
				++lines;
				break;
			case 2: {
				const auto count = static_cast<Sci::Line>(1 + next() % 4);
				levels.InsertLines(line, count);
				before.InsertLines(line, count);
				tabs.InsertLines(line, count);
				originalTabs.InsertLines(line, count);
				lines += count;
				break;
			}
			case 3:
			case 4:
				if (lines > 1) {
					const auto remove = action == 3 ? line : lines - 1;
					levels.RemoveLine(remove);
					before.RemoveLine(remove);
					tabs.RemoveLine(remove);
					originalTabs.RemoveLine(remove);
					--lines;
				}
				break;
			case 5:
			case 6:
			case 7:
			case 8: {
				const int flags = (next() % 2 ? header : 0) | (next() % 2 ? whitespace : 0);
				const int level = (foldBase + static_cast<int>(next() % 15)) | flags;
				const Sci::Line where = action == 8 ? lines : line;
				if (levels.SetLevel(where, level, lines) != before.SetLevel(where, level, lines))
					return false;
				break;
			}
			case 9:
				if (tabs.ClearTabstops(line) != originalTabs.ClearTabstops(line))
					return false;
				break;
			default: {
				const auto x = samples[next() % (sizeof(samples) / sizeof(samples[0]))];
				if (tabs.AddTabstop(line, x) != originalTabs.AddTabstop(line, x) ||
					tabs.AddTabstop(line, x) != originalTabs.AddTabstop(line, x))
					return false;
				break;
			}
			}
			for (Sci::Line check = 0; check < lines + 3; ++check) {
				if (levels.GetLevel(check) != before.GetLevel(check) ||
					levels.GetFoldParent(check) != before.GetFoldParent(check)) {
					std::fprintf(stderr, "Line level sample %d, step %d, line %td\n", sample, step, check);
					return false;
				}
				for (const int x : samples) {
					if (tabs.GetNextTabstop(check, x) != originalTabs.GetNextTabstop(check, x)) {
						std::fprintf(stderr, "Tab stop sample %d, step %d, line %td\n", sample, step, check);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_line_levels_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}

