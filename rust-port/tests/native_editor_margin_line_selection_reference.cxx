// Compare the original physical-line and wrapped-display selection callbacks.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <utility>
#include <vector>

#include "Position.h"

namespace NotexMarginLineSelectionReference {
enum class Lookup { DocumentLine, DocumentStart, DisplayStart, DisplayEnd, OutsideCharacter, Apply };
using Visit = std::pair<Lookup, Sci::Position>;

struct Document {
	std::vector<Sci::Position> starts;
	std::vector<Sci::Position> characters;
	std::vector<Visit> visits;
	size_t fail = 0;

	void Log(Lookup operation, Sci::Position value) {
		visits.emplace_back(operation, value);
		if (visits.size() == fail)
			throw std::runtime_error("fixture boundary failure");
	}
	Sci::Line SciLineFromPosition(Sci::Position position) {
		Log(Lookup::DocumentLine, position);
		return std::max<ptrdiff_t>(0, std::upper_bound(starts.begin(), starts.end() - 1, position) - starts.begin() - 1);
	}
	Sci::Position LineStart(Sci::Line line) {
		Log(Lookup::DocumentStart, line);
		return starts[std::clamp<Sci::Line>(line, 0, starts.size() - 1)];
	}
	Sci::Position MovePositionOutsideChar(Sci::Position position, int direction) {
		if (direction != 1)
			throw std::logic_error("fixture requires forward movement");
		Log(Lookup::OutsideCharacter, position);
		const auto found = std::lower_bound(characters.begin(), characters.end(), position);
		return found == characters.end() ? characters.back() : *found;
	}
};

struct Editor {
	Document *pdoc;
	std::vector<Sci::Position> sublines;
	std::pair<Sci::Position, Sci::Position> selected{-1, -1};
	void LineSelection(Sci::Position caret, Sci::Position anchor, bool wholeLine);
	void LineSelectionPort(Sci::Position caret, Sci::Position anchor, bool wholeLine);
	Sci::Position StartEndDisplayLine(Sci::Position position, bool start) {
		pdoc->Log(start ? Lookup::DisplayStart : Lookup::DisplayEnd, position);
		const auto next = std::upper_bound(sublines.begin() + 1, sublines.end() - 1, position);
		return start ? *(next - 1) : *next - 1;
	}
	void TrimAndSetSelection(Sci::Position caret, Sci::Position anchor) {
		pdoc->Log(Lookup::Apply, caret);
		selected = {caret, anchor};
	}
};

#include "notex_reference_editor_margin_line_selection.inc"
#include "notex_editor_margin_line_selection_bridge.inc"

bool CompareAll() {
	uint32_t random = 0x25c91f7b;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	size_t total = 0;
	for (size_t sample = 0; sample < 512; ++sample) {
		Document reference;
		std::vector<Sci::Position> sublines;
		Sci::Position length = 0;
		reference.characters.push_back(0);
		for (size_t line = 0; line <= sample % 18; ++line) {
			reference.starts.push_back(length);
			sublines.push_back(length);
			for (size_t unit = 0, count = next() % 20; unit < count; ++unit) {
				if (unit > 0 && next() % 4 == 0)
					sublines.push_back(length);
				length += 1 + next() % 4;
				reference.characters.push_back(length);
			}
			if (line != sample % 18) {
				length += 1 + next() % 3;
				reference.characters.push_back(length);
			}
		}
		reference.starts.push_back(length);
		sublines.push_back(length);
		Document migrated = reference;
		Editor old{&reference, sublines};
		Editor port{&migrated, sublines};
		for (size_t query = 0; query < 128; ++query) {
			const auto caret = static_cast<Sci::Position>(next() % (length + 9)) - 4;
			const auto anchor = query % 3 ? static_cast<Sci::Position>(next() % (length + 9)) - 4 : caret;
			const bool wholeLine = query % 2;
			reference.visits.clear();
			migrated.visits.clear();
			reference.fail = migrated.fail = query % 11 == 0 ? next() % 6 : 0;
			old.selected = port.selected = {-1, -1};
			bool oldFailure = false;
			bool portFailure = false;
			try { old.LineSelection(caret, anchor, wholeLine); }
			catch (const std::runtime_error &) { oldFailure = true; }
			try { port.LineSelectionPort(caret, anchor, wholeLine); }
			catch (const std::runtime_error &) { portFailure = true; }
			if (oldFailure != portFailure || old.selected != port.selected || reference.visits != migrated.visits) {
				std::fprintf(stderr, "Margin line selection differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
			++total;
		}
	}
	std::printf("PASS: %zu exact original margin selection ranges, callback orders and failures\n", total);
	return true;
}
}

extern "C" bool notex_compare_editor_margin_line_selection_reference() {
	return NotexMarginLineSelectionReference::CompareAll();
}
