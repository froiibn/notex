// Compare the Rust wrapped-subline search and measured endpoints with Scintilla.

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <vector>

#include "ScintillaTypes.h"

namespace NotexSublineLookupReference {

using Scintilla::FlagSet;
using XYPOSITION = double;

enum class PointEnd { start = 0, lineEnd = 1, subLineEnd = 2, endEither = 3 };
struct Point { double x = 0; double y = 0; };
struct Range { int start; int end; };

struct Layout {
	std::unique_ptr<int[]> lineStarts;
	int lines;
	int numCharsBeforeEOL;
	int numCharsInLine;
	XYPOSITION wrapIndent;
	Layout(const std::vector<int> &starts, int rowCount, int visible, int total, double indent) :
		lines(rowCount), numCharsBeforeEOL(visible), numCharsInLine(total), wrapIndent(indent) {
		if (rowCount > 1) {
			lineStarts = std::make_unique<int[]>(rowCount);
			std::copy(starts.begin(), starts.end(), lineStarts.get());
		}
	}
	int LineStart(int line) const noexcept {
		if (line <= 0)
			return 0;
		return line >= lines || !lineStarts ? numCharsInLine : lineStarts[line];
	}
	enum class Scope { visibleOnly, includeEnd };
	int LineLastVisible(int line, Scope scope) const noexcept {
		if (line < 0)
			return 0;
		if (line >= lines - 1 || !lineStarts)
			return scope == Scope::visibleOnly ? numCharsBeforeEOL : numCharsInLine;
		return lineStarts[line + 1];
	}
	Range SubLineRange(int subLine, Scope scope) const noexcept {
		return {LineStart(subLine), LineLastVisible(subLine, scope)};
	}
	XYPOSITION GetWidth(int end, int start) const noexcept {
		return (static_cast<double>(end) * (end + 0.5) - static_cast<double>(start) * (start + 0.5)) / 9.0;
	}
};

namespace Original {
struct LineLayout : Layout {
	using Layout::Layout;
	int SubLineFromPosition(int posInLine, PointEnd pe) const noexcept;
	Point PointFromPosition(int posInLine, int lineHeight, PointEnd pe) const noexcept;
};

#include "notex_reference_subline_lookup.inc"

}

namespace Ported {
struct LineLayout : Layout {
	using Layout::Layout;
	int SubLineFromPosition(int posInLine, PointEnd pe) const noexcept;
	Point PointFromPosition(int posInLine, int lineHeight, PointEnd pe) const noexcept;
};

#include "notex_subline_lookup_adapter.inc"

}

bool Compare() {
	uint32_t random = 0xb94261f8;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 512; ++sample) {
		const int lines = sample % 17 == 1 ? 2048 : sample % 9 == 0 ? 0 : sample % 9 == 1 ? 1 :
			2 + static_cast<int>(next() % 31);
		std::vector<int> starts{0};
		for (int line = 1; line < lines; ++line)
			starts.push_back(starts.back() + static_cast<int>(next() % 17));
		const int total = starts.back() + static_cast<int>(next() % 12);
		const int beforeEOL = std::max(0, total - static_cast<int>(next() % 7));
		const double indent = static_cast<int>(next() % 64) / 4.0;
		const int height = sample % 57 - 4;
		const Original::LineLayout original(starts, lines, beforeEOL, total, indent);
		const Ported::LineLayout migrated(starts, lines, beforeEOL, total, indent);
		for (int query = 0; query < 24; ++query) {
			const int position = query == 0 ? -1 : query == 1 ? 0 : query == 2 ? total + 1 : query == 3 ? total :
				query < 8 ? beforeEOL + query - 5 : query < 16 ? starts[next() % starts.size()] :
				static_cast<int>(next() % (total + 1));
			for (int bits = 0; bits < 8; ++bits) {
				const auto mode = static_cast<PointEnd>(bits);
				const int expectedRow = original.SubLineFromPosition(position, mode);
				const int actualRow = migrated.SubLineFromPosition(position, mode);
				const auto expectedPoint = original.PointFromPosition(position, height, mode);
				const auto actualPoint = migrated.PointFromPosition(position, height, mode);
				if (expectedRow != actualRow || expectedPoint.x != actualPoint.x || expectedPoint.y != actualPoint.y) {
					std::fprintf(stderr, "Wrapped subline differed on sample=%d pos=%d mode=%d: row=%d/%d (%g,%g)/(%g,%g)\n",
						sample, position, bits, expectedRow, actualRow, expectedPoint.x, expectedPoint.y, actualPoint.x, actualPoint.y);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_subline_lookup_reference() {
	return NotexSublineLookupReference::Compare();
}
