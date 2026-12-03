// Compare original double-click word drag endpoints, lookup order and errors.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <utility>
#include <vector>

#include "Position.h"

namespace NotexWordSelectionReference {
enum class Lookup { LineEnd, LineStart, CharacterBefore, CharacterAfter, WordStart, WordEnd, Apply };
using Visit = std::pair<Lookup, Sci::Position>;

struct Document {
	std::vector<Sci::Position> starts;
	std::vector<Sci::Position> ends;
	std::vector<Sci::Position> characters;
	std::vector<Sci::Position> words;
	mutable std::vector<Visit> visits;
	size_t fail = 0;

	void Log(Lookup operation, Sci::Position value) const {
		visits.emplace_back(operation, value);
		if (visits.size() == fail)
			throw std::runtime_error("fixture boundary failure");
	}
	bool IsLineEndPosition(Sci::Position position) const {
		Log(Lookup::LineEnd, position);
		return std::binary_search(ends.begin(), ends.end(), position);
	}
	Sci::Position LineStartPosition(Sci::Position position) const {
		Log(Lookup::LineStart, position);
		const auto after = std::upper_bound(starts.begin(), starts.end(), position);
		return after == starts.begin() ? starts.front() : *(after - 1);
	}
	Sci::Position MovePositionOutsideChar(Sci::Position position, int direction) const {
		Log(direction < 0 ? Lookup::CharacterBefore : Lookup::CharacterAfter, position);
		if (direction < 0) {
			const auto found = std::upper_bound(characters.begin(), characters.end(), position);
			return found == characters.begin() ? characters.front() : *(found - 1);
		}
		const auto found = std::lower_bound(characters.begin(), characters.end(), position);
		return found == characters.end() ? characters.back() : *found;
	}
	Sci::Position ExtendWordSelect(Sci::Position position, int direction) const {
		Log(direction < 0 ? Lookup::WordStart : Lookup::WordEnd, position);
		if (direction < 0) {
			const auto found = std::upper_bound(words.begin(), words.end(), position);
			return found == words.begin() ? words.front() : *(found - 1);
		}
		const auto found = std::lower_bound(words.begin(), words.end(), position);
		return found == words.end() ? words.back() : *found;
	}
};

struct Editor {
	Document *pdoc;
	Sci::Position wordSelectAnchorStartPos = 0;
	Sci::Position wordSelectAnchorEndPos = 0;
	Sci::Position originalAnchorPos = 0;
	std::pair<Sci::Position, Sci::Position> selected{-1, -1};
	void WordSelection(Sci::Position pos);
	void WordSelectionPort(Sci::Position pos);
	void TrimAndSetSelection(Sci::Position caret, Sci::Position anchor) {
		pdoc->Log(Lookup::Apply, caret);
		selected = {caret, anchor};
	}
};

#include "notex_reference_editor_word_selection.inc"
#include "notex_editor_word_selection_bridge.inc"

bool CompareAll() {
	uint32_t random = 0x4f95d2f1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	size_t total = 0;
	for (size_t sample = 0; sample < 512; ++sample) {
		Document reference;
		Sci::Position length = 0;
		reference.characters.push_back(0);
		reference.words.push_back(0);
		for (size_t line = 0; line <= sample % 18; ++line) {
			reference.starts.push_back(length);
			for (size_t unit = 0, count = next() % 20; unit < count; ++unit) {
				length += 1 + next() % 4;
				reference.characters.push_back(length);
				if (next() % 5 == 0)
					reference.words.push_back(length);
			}
			reference.ends.push_back(length);
			if (line != sample % 18) {
				length += 1 + next() % 3;
				reference.characters.push_back(length);
				reference.words.push_back(length);
			}
		}
		reference.words.push_back(length);
		Document migrated = reference;
		Editor old{&reference};
		Editor port{&migrated};
		for (size_t query = 0; query < 128; ++query) {
			const auto randomPosition = [&]() { return static_cast<Sci::Position>(next() % (length + 9)) - 4; };
			const Sci::Position first = randomPosition();
			const Sci::Position last = randomPosition();
			const Sci::Position start = std::min(first, last);
			const Sci::Position end = std::max(first, last);
			const Sci::Position origin = start + static_cast<Sci::Position>(next() % (end - start + 1));
			const auto position = query % 4 == 0 ? reference.starts[next() % reference.starts.size()]
				: query % 4 == 1 ? reference.ends[next() % reference.ends.size()] : randomPosition();
			old.wordSelectAnchorStartPos = port.wordSelectAnchorStartPos = start;
			old.wordSelectAnchorEndPos = port.wordSelectAnchorEndPos = end;
			old.originalAnchorPos = port.originalAnchorPos = origin;
			reference.visits.clear();
			migrated.visits.clear();
			reference.fail = migrated.fail = query % 11 == 0 ? next() % 5 : 0;
			old.selected = port.selected = {-1, -1};
			bool oldFailure = false;
			bool portFailure = false;
			try { old.WordSelection(position); }
			catch (const std::runtime_error &) { oldFailure = true; }
			try { port.WordSelectionPort(position); }
			catch (const std::runtime_error &) { portFailure = true; }
			if (oldFailure != portFailure || old.selected != port.selected || reference.visits != migrated.visits) {
				std::fprintf(stderr, "Word selection differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
			++total;
		}
	}
	std::printf("PASS: %zu original word selection endpoints and lookup/exception traces\n", total);
	return true;
}
}

extern "C" bool notex_compare_editor_word_selection_reference() {
	return NotexWordSelectionReference::CompareAll();
}
