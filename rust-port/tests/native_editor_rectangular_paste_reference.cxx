// Compare the original rectangular-paste row events and native insertion order.
#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "CharacterType.h"

namespace NotexRectanglePasteReference {

using Scintilla::Internal::IsEOLCharacter;
using XYPOSITION = float;
constexpr Sci::Position Stride = 100000;

#include "notex_editor_rectangular_paste_bridge.inc"

enum class Action { Place, Insert };

struct Event {
	Action action;
	Sci::Position position;
	std::string text;
	bool operator==(const Event &other) const {
		return action == other.action && position == other.position && text == other.text;
	}
};

struct Caret {
	Sci::Position position = 0;
	void SetPosition(Sci::Position value) noexcept { position = value; }
	void Add(Sci::Position delta) noexcept { position += delta; }
};

struct SelectionRange {
	Caret caret;
};

struct Selection {
	SelectionRange range;
	SelectionRange &RangeMain() noexcept { return range; }
	Sci::Position MainCaret() const noexcept { return range.caret.position; }
};

struct Document {
	Sci::Line total = 1;
	std::string_view eol = "\r\n";
	std::vector<Event> events;
	bool rejectNul = false;
	Sci::Line LinesTotal() const noexcept { return total; }
	Sci::Position LengthNoExcept() const noexcept { return Stride * 10000; }
	std::string_view EOLString() const noexcept { return eol; }
	int Width(Sci::Line line) const noexcept { return static_cast<int>((line * 3) % 13); }
	bool IsLineEndPosition(Sci::Position position) const noexcept {
		return position % Stride == Width(position / Stride);
	}
	Sci::Position InsertString(Sci::Position position, const char *value, size_t length) {
		return InsertString(position, std::string_view(value, length));
	}
	Sci::Position InsertString(Sci::Position position, std::string_view value) {
		events.push_back({Action::Insert, position, std::string(value)});
		if (position == LengthNoExcept())
			++total;
		return rejectNul && value == std::string_view("\0", 1) ? 0 : static_cast<Sci::Position>(value.size());
	}
};

struct Editor {
	Selection sel;
	Document *pdoc;
	int XFromPosition(const Caret &caret) const noexcept { return static_cast<int>(caret.position % Stride); }
	Sci::Position PositionFromLineX(Sci::Line line, int x) {
		const Sci::Position position = line * Stride + std::min(x, pdoc->Width(line));
		pdoc->events.push_back({Action::Place, position, {}});
		return position;
	}
	void Original(std::string_view text, Sci::Line line, int xInsert) {
		bool prevCr = false;
		constexpr Sci::Position maxBatchSpaces = 8192;
		const XYPOSITION maxSpaceWidth = 1;
#include "notex_reference_editor_rectangular_paste.inc"
	}
	void Migrated(std::string_view text, Sci::Line line, int xInsert) {
		bool prevCr = false;
		constexpr Sci::Position maxBatchSpaces = 8192;
		const XYPOSITION maxSpaceWidth = 1;
#include "notex_editor_rectangular_paste_loop.inc"
	}
};

bool Compare(std::string_view text, Sci::Line start, int x, std::string_view eol, bool rejectNul) {
	Document expected{start + 1, eol, {}, rejectNul};
	Document actual = expected;
	Editor old{{{{start * Stride + x}}}, &expected};
	Editor migrated{{{{start * Stride + x}}}, &actual};
	old.Original(text, start, x);
	migrated.Migrated(text, start, x);
	return expected.events == actual.events && expected.total == actual.total &&
		old.sel.MainCaret() == migrated.sel.MainCaret();
}

bool CompareAll() {
	if (!Compare("\r\n\nX\r\r\nY\r\n", 2, 9001, "\r\n", false))
		return false;
	if (!Compare("\r\n\r\n", 0, 0, "\n", false))
		return false;

	uint32_t random = 0xf84c621b;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		for (size_t query = 0; query < 64; ++query) {
			std::string bytes;
			for (size_t i = 0, length = (sample + query) % 67; i < length; ++i) {
				const auto value = next();
				bytes += value % 7 == 0 ? '\r' : value % 7 == 1 ? '\n' :
					value % 7 == 2 ? '\0' : static_cast<char>(value);
			}
			const std::string_view eols[] = {"\r\n", "\r", "\n"};
			if (!Compare(bytes, next() % 8, next() % 24, eols[query % 3], sample % 5 == 1)) {
				std::fprintf(stderr, "Rectangular paste differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_rectangular_paste_reference() {
	return NotexRectanglePasteReference::CompareAll();
}
