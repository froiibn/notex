// Compare the original Scintilla whole-line move range plan.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <vector>

#include "Position.h"

namespace NotexMoveLinesReference {

#include "notex_editor_move_lines_bridge.inc"

struct Document {
	std::vector<Sci::Position> starts{0};
	Sci::Position length = 0;
	Sci::Position Length() const noexcept { return length; }
	Sci::Line LinesTotal() const noexcept { return static_cast<Sci::Line>(starts.size()); }
	Sci::Position LineStart(Sci::Line line) const noexcept {
		return line < 0 ? 0 : line >= LinesTotal() ? Length() : starts[line];
	}
	Sci::Line SciLineFromPosition(Sci::Position position) const noexcept {
		const auto iter = std::upper_bound(starts.begin(), starts.end(), position);
		return std::max<Sci::Line>(0, (iter - starts.begin()) - 1);
	}
};

struct SelectionPosition {
	Sci::Position position;
	Sci::Position Position() const noexcept { return position; }
};

struct Editor {
	Document *pdoc;
	SelectionPosition start;
	SelectionPosition end;
	SelectionPosition SelectionStart() const noexcept { return start; }
	SelectionPosition SelectionEnd() const noexcept { return end; }

	void Original(int lineDelta, NotexMoveLineRange &result) {
#include "notex_reference_editor_move_lines.inc"
		result = {selectionStart, selectionEnd, appendEol,
			lineDelta > 0 && selectionEnd == pdoc->LineStart(pdoc->LinesTotal() - 1), true};
	}
	void Migrated(int lineDelta, NotexMoveLineRange &result) {
#include "notex_editor_move_lines_plan.inc"
		result = {selectionStart, selectionEnd, appendEol, plan.trimFinalEol, true};
	}
};

bool CompareAll() {
	uint32_t random = 0x654e07a1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		Document document;
		for (size_t line = 0; line < sample % 53; ++line) {
			document.length += 1 + next() % 4097;
			document.starts.push_back(document.length);
		}
		if (sample % 4 != 0)
			document.length += 1 + next() % 4097;
		const auto length = document.Length();
		for (size_t query = 0; query < 128; ++query) {
			Sci::Position start = query % 7 == 0 ? 0 :
				query % 7 == 1 ? length : next() % (length + 1);
			Sci::Position end = query % 9 == 0 ? start :
				query % 9 == 1 ? document.LineStart(next() % document.LinesTotal()) : next() % (length + 1);
			if (start > end)
				std::swap(start, end);
			Editor editor{&document, {start}, {end}};
			for (const int direction : {-1,0,1}) {
				NotexMoveLineRange expected{};
				NotexMoveLineRange actual{};
				editor.Original(direction, expected);
				editor.Migrated(direction, actual);
				if (expected.active != actual.active ||
					(expected.active && (expected.start != actual.start || expected.end != actual.end ||
					expected.appendEol != actual.appendEol || expected.trimFinalEol != actual.trimFinalEol))) {
					std::fprintf(stderr, "Move-line plan differs sample=%zu query=%zu direction=%d\n", sample, query, direction);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_move_lines_reference() {
	return NotexMoveLinesReference::CompareAll();
}
