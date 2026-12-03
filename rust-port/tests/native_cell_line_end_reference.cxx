// Compare Scintilla line end positions over original and migrated suffix geometry.
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "Position.h"
#include "UniConversion.h"

namespace NotexCellLineEndReference {

using Scintilla::LineEndType;
using namespace Scintilla::Internal;

struct CellBuffer {
	std::string_view left;
	std::string_view right;
	std::vector<Sci::Position> starts;
	LineEndType lineEndType;

	Sci::Line Lines() const noexcept { return static_cast<Sci::Line>(starts.size()); }
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(left.size() + right.size()); }
	LineEndType GetLineEndTypes() const noexcept { return lineEndType; }
	Sci::Position LineStart(Sci::Line line) const noexcept {
		return line < 0 ? 0 : line >= Lines() ? Length() : starts[line];
	}
	unsigned char UCharAt(Sci::Position position) const noexcept {
		if (position < 0 || position >= Length())
			return 0;
		const auto index = static_cast<size_t>(position);
		return static_cast<unsigned char>(index < left.size() ? left[index] : right[index - left.size()]);
	}
	char CharAt(Sci::Position position) const noexcept { return static_cast<char>(UCharAt(position)); }
	Sci::Position LineEnd(Sci::Line line) const noexcept;
	Sci::Position LineEndPort(Sci::Line line) const noexcept;
};

#include "notex_reference_cell_line_end.inc"
#include "notex_cell_line_end_bridge.inc"

bool Compare() {
	uint32_t random = 0x617a5eb7;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	constexpr std::string_view endings[] = {
		"\r\n", "\r", "\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9",
		"\xc2", "\xe2\x80", "\xe2\x81\xa8", "\x85", "\n\r", "\rX", ""
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string bytes;
		std::vector<Sci::Position> starts{0};
		const auto lines = sample % 43;
		for (size_t line = 0; line < lines; ++line) {
			for (size_t byte = 0, size = next() % 13; byte < size; ++byte)
				bytes += static_cast<char>(next());
			bytes += endings[next() % std::size(endings)];
			starts.push_back(static_cast<Sci::Position>(bytes.size()));
		}
		for (size_t tail = 0; tail < sample % 23; ++tail)
			bytes += tail % 5 ? static_cast<char>(next()) : '\0';
		for (const LineEndType mode : {LineEndType::Default, LineEndType::Unicode, static_cast<LineEndType>(3)}) {
			for (size_t gap = 0; gap < 4; ++gap) {
				const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
				const std::string left = bytes.substr(0, split);
				const std::string right = bytes.substr(split);
				const CellBuffer buffer{left, right, starts, mode};
				for (size_t query = 0; query < 64; ++query) {
					const auto line = query < 4 ? static_cast<Sci::Line>(query) - 2 :
						query == 4 ? buffer.Lines() - 1 : query == 5 ? buffer.Lines() + 2 :
						static_cast<Sci::Line>(next() % (starts.size() + 5)) - 2;
					const auto expected = buffer.LineEnd(line);
					const auto actual = buffer.LineEndPort(line);
					if (expected != actual) {
						std::fprintf(stderr, "Cell line end differs sample=%zu gap=%zu line=%td mode=%d\n",
							sample, gap, line, static_cast<int>(mode));
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_cell_line_end_reference() {
	return NotexCellLineEndReference::Compare();
}
