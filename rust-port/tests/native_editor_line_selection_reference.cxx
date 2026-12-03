// Compare Scintilla's original line-selection endpoints and lookup order.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/Selection.h"
#undef Scintilla

namespace NotexLineSelectionReference {

using NotexReferenceScintilla::Internal::SelectionPosition;
using NotexReferenceScintilla::Internal::SelectionRange;

struct Document {
	std::vector<std::pair<Sci::Position,Sci::Position>> lines;
	mutable std::vector<std::pair<bool,Sci::Position>> visits;
	size_t Line(Sci::Position position) const noexcept {
		const auto end = std::upper_bound(lines.begin(),lines.end(),position,
			[](Sci::Position byte,const auto &range) { return byte < range.first; });
		return static_cast<size_t>(std::max<ptrdiff_t>(0,(end - lines.begin()) - 1));
	}
	Sci::Position LineStartPosition(Sci::Position position) const noexcept {
		visits.emplace_back(false,position);
		return lines[Line(position)].first;
	}
	Sci::Position LineEndPosition(Sci::Position position) const noexcept {
		visits.emplace_back(true,position);
		return lines[Line(position)].second;
	}
};

struct Editor {
	Document *pdoc;
	SelectionRange LineSelectionRange(SelectionPosition caret,SelectionPosition anchor) const noexcept;
	SelectionRange LineSelectionRangePort(SelectionPosition caret,SelectionPosition anchor) const noexcept;
};

#include "notex_reference_editor_line_selection.inc"
#include "notex_editor_line_selection_bridge.inc"

bool CompareAll() {
	uint32_t random = 0xa876f35c;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		Document reference;
		Sci::Position length = 0;
		for (size_t line = 0; line <= sample % 37; ++line) {
			const auto start = length;
			length += line % 5 ? next() % 91 : 0;
			reference.lines.emplace_back(start,length);
			if (line != sample % 37)
				length += 1 + next() % 3;
		}
		Document migrated = reference;
		const Editor old{&reference};
		const Editor port{&migrated};
		for (size_t query = 0; query < 128; ++query) {
			const auto caretByte = static_cast<Sci::Position>(next() % (length + 7)) - 3;
			const auto anchorByte = query % 3 ? static_cast<Sci::Position>(next() % (length + 7)) - 3 : caretByte;
			const SelectionPosition caret(caretByte,static_cast<Sci::Position>(next() % 27) - 2);
			const SelectionPosition anchor(anchorByte,static_cast<Sci::Position>(next() % 27) - 2);
			reference.visits.clear();
			migrated.visits.clear();
			const auto expected = old.LineSelectionRange(caret,anchor);
			const auto result = port.LineSelectionRangePort(caret,anchor);
			if (!(expected == result) || reference.visits != migrated.visits) {
				std::fprintf(stderr, "Line selection differs sample=%zu query=%zu\n",sample,query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_line_selection_reference() {
	return NotexLineSelectionReference::CompareAll();
}
