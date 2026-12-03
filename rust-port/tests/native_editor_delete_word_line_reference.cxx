// Compare the extracted original deletion command and all of its effects.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <utility>
#include <vector>

#include "ScintillaMessages.h"
#include "ScintillaTypes.h"
#include "Position.h"

namespace NotexDeleteWordLineReference {
using Scintilla::Message;
enum class Effect {
	Drop, Invalidate, BeginUndo, EndUndo, Virtual, PreviousWord, NextWord, WordEnd,
	LineStart, LineEnd, Protect, Delete, Dedupe, Caret, X,
};
struct Visit {
	Effect effect;
	Sci::Position first;
	Sci::Position second;
	bool operator==(const Visit &other) const noexcept {
		return effect == other.effect && first == other.first && second == other.second;
	}
};
struct BytePosition {
	Sci::Position byte;
	Sci::Position virtualSpace;
	Sci::Position PositionValue() const noexcept { return byte; }
	bool operator==(const BytePosition &other) const noexcept {
		return byte == other.byte && virtualSpace == other.virtualSpace;
	}
};
struct SelectionPosition : BytePosition {
	explicit SelectionPosition(Sci::Position byte_ = 0, Sci::Position virtualSpace_ = 0) noexcept :
		BytePosition{byte_, virtualSpace_} {}
	Sci::Position Position() const noexcept { return PositionValue(); }
};
struct SelectionRange {
	SelectionPosition caret;
	explicit SelectionRange(SelectionPosition caret_) noexcept : caret(caret_) {}
	void ClearVirtualSpace() noexcept { caret.virtualSpace = 0; }
	bool operator==(const SelectionRange &other) const noexcept { return caret == other.caret; }
};
struct Selection {
	std::vector<SelectionRange> ranges;
	size_t Count() const noexcept { return ranges.size(); }
	SelectionRange &Range(size_t r) { return ranges[r]; }
	SelectionRange &RangeMain() { return ranges.front(); }
	void DropAdditionalRanges() { ranges.erase(ranges.begin() + 1, ranges.end()); }
	void RemoveDuplicates() { ranges.erase(std::unique(ranges.begin(), ranges.end()), ranges.end()); }
};
struct Range {
	Sci::Position start = 0;
	Sci::Position end = 0;
	Range() = default;
	Range(Sci::Position start_, Sci::Position end_) : start(start_), end(end_) {}
};

struct Document {
	std::vector<Sci::Position> lines;
	std::vector<Sci::Position> words;
	mutable std::vector<Visit> visits;
	size_t fail = 0;
	bool protectedText = false;
	void Log(Effect effect, Sci::Position first = 0, Sci::Position second = 0) const {
		visits.push_back({effect, first, second});
		if (visits.size() == fail)
			throw std::runtime_error("fixture callback failure");
	}
	Sci::Position NextWordStart(Sci::Position pos, int direction) const {
		Log(direction < 0 ? Effect::PreviousWord : Effect::NextWord, pos);
		if (direction < 0) {
			const auto previous = std::lower_bound(words.begin(), words.end(), pos);
			return previous == words.begin() ? words.front() : *(previous - 1);
		}
		const auto next = std::upper_bound(words.begin(), words.end(), pos);
		return next == words.end() ? words.back() : *next;
	}
	Sci::Position NextWordEnd(Sci::Position pos, int direction) const {
		Log(Effect::WordEnd, pos, direction);
		const auto next = std::upper_bound(words.begin(), words.end(), pos);
		return next == words.end() ? words.back() : *next - 1;
	}
	Sci::Position LineStartPosition(Sci::Position pos) const {
		Log(Effect::LineStart, pos);
		const auto next = std::upper_bound(lines.begin(), lines.end(), pos);
		return next == lines.begin() ? lines.front() : *(next - 1);
	}
	Sci::Position LineEndPosition(Sci::Position pos) const {
		Log(Effect::LineEnd, pos);
		const auto next = std::upper_bound(lines.begin(), lines.end(), pos);
		return next == lines.end() ? lines.back() : *next - 1;
	}
	void DeleteChars(Sci::Position pos, Sci::Position len) { Log(Effect::Delete, pos, len); }
};

struct UndoGroup {
	Document *document;
	bool active;
	UndoGroup(Document *document_, bool active_) : document(document_), active(active_) {
		if (active)
			document->Log(Effect::BeginUndo);
	}
	~UndoGroup() noexcept {
		if (active)
			document->visits.push_back({Effect::EndUndo, 0, 0});
	}
};

template <typename T, typename... U>
bool AnyOf(T choice, U... options) noexcept {
	return ((choice == options) || ...);
}

struct Editor {
	Document *pdoc;
	Selection sel;
	bool additionalSelectionTyping;
	int caretPolicies = 0;
	int DelWordOrLine(Message message);
	int DelWordOrLinePort(Message message);
	void InvalidateWholeSelection() { pdoc->Log(Effect::Invalidate); }
	SelectionPosition RealizeVirtualSpace(SelectionPosition position) {
		pdoc->Log(Effect::Virtual, position.byte, position.virtualSpace);
		return SelectionPosition(position.byte + position.virtualSpace);
	}
	bool RangeContainsProtected(Sci::Position start, Sci::Position end) const {
		pdoc->Log(Effect::Protect, start, end);
		return pdoc->protectedText && start <= 12 && end > 12;
	}
	void MovedCaret(SelectionPosition caret, SelectionPosition previous, bool visible, int) {
		pdoc->Log(Effect::Caret, caret.byte, visible ? previous.byte : 0);
	}
	void SetLastXChosen() { pdoc->Log(Effect::X); }
};

#include "notex_reference_editor_delete_word_line.inc"
#include "notex_editor_delete_word_line_bridge.inc"

bool CompareAll() {
	constexpr Message commands[] = {Message::DelWordLeft, Message::DelWordRight, Message::DelWordRightEnd,
		Message::DelLineLeft, Message::DelLineRight, Message::Null};
	uint32_t random = 0x4862be85;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	size_t total = 0;
	for (size_t sample = 0; sample < 512; ++sample) {
		Document reference;
		Sci::Position length = 0;
		reference.lines.push_back(0);
		reference.words.push_back(0);
		for (size_t line = 0; line <= sample % 18; ++line) {
			for (size_t unit = 0, count = next() % 12; unit < count; ++unit) {
				length += 1 + next() % 10;
				reference.words.push_back(length);
			}
			if (line != sample % 18) {
				length += 1 + next() % 3;
				reference.lines.push_back(length);
			}
		}
		reference.lines.push_back(length);
		reference.words.push_back(length);
		Document migrated = reference;
		for (size_t query = 0; query < 128; ++query) {
			const Message command = commands[query % (sizeof(commands) / sizeof(commands[0]))];
			Selection selection;
			for (size_t index = 0, count = 1 + next() % 5; index < count; ++index) {
				const auto caret = static_cast<Sci::Position>(next() % (length + 1));
				const auto virtualSpace = static_cast<Sci::Position>(next() % 9);
				selection.ranges.emplace_back(SelectionPosition(caret, virtualSpace));
			}
			const bool additional = query % 2;
			Editor old{&reference, selection, additional};
			Editor port{&migrated, selection, additional};
			reference.visits.clear();
			migrated.visits.clear();
			reference.visits.reserve(64);
			migrated.visits.reserve(64);
			reference.fail = migrated.fail = query % 11 == 0 ? next() % 13 : 0;
			reference.protectedText = migrated.protectedText = query % 3 == 0;
			int oldResult = -1;
			int portResult = -1;
			try { oldResult = old.DelWordOrLine(command); }
			catch (const std::runtime_error &) {}
			try { portResult = port.DelWordOrLinePort(command); }
			catch (const std::runtime_error &) {}
			if (oldResult != portResult || old.sel.ranges != port.sel.ranges || reference.visits != migrated.visits) {
				std::fprintf(stderr, "Delete word/line differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
			++total;
		}
	}
	std::printf("PASS: %zu original deletion effects, boundary order and exception traces\n", total);
	return true;
}
}

extern "C" bool notex_compare_editor_delete_word_line_reference() {
	return NotexDeleteWordLineReference::CompareAll();
}
