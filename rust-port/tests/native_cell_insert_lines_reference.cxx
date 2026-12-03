// Compare original and migrated insertion planning and line-vector replay.

#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "ScintillaTypes.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla

namespace NotexCellInsertLinesReference {

using Scintilla::LineEndType;
using namespace NotexReferenceScintilla::Internal;

#include "notex_cell_insert_lines_declarations.inc"

enum class Operation { Bulk, Insert, Patch, Remove };

struct Event {
	Operation operation;
	Sci::Line line;
	std::vector<Sci::Position> positions;
	bool atLineStart;
	bool operator==(const Event &other) const noexcept {
		return operation == other.operation && line == other.line && positions == other.positions && atLineStart == other.atLineStart;
	}
};

struct Vector {
	std::vector<Event> events;
	size_t throwAt;
	void Record(Event event) {
		if (events.size() == throwAt)
			throw std::runtime_error("injected insertion replay failure");
		events.push_back(event);
	}
	void InsertLines(Sci::Line line, const Sci::Position *positions, size_t count, bool atLineStart) {
		Record({Operation::Bulk, line, {positions, positions + count}, atLineStart});
	}
	void SetLineStart(Sci::Line line, Sci::Position position) {
		Record({Operation::Patch, line, {position}, false});
	}
};

struct Surrounding {
	unsigned char before;
	unsigned char previous;
	unsigned char after;
	unsigned char afterSecond;
};

struct Buffer {
	Sci::Position endPosition;
	Surrounding around;
	unsigned char ValueAt(Sci::Position position) const noexcept {
		return position == endPosition ? around.after : position == endPosition + 1 ? around.afterSecond : 0;
	}
};

struct Result {
	Sci::Line lineStart;
	Sci::Line lineInsert;
	bool simple;
	bool operator==(const Result &other) const noexcept {
		return lineStart == other.lineStart && lineInsert == other.lineInsert && simple == other.simple;
	}
};

struct CellBuffer {
	Vector vector;
	Vector *plv = &vector;
	Buffer substance;
	LineEndType utf8LineEnds;
	Result result{};

	CellBuffer(Sci::Position endPosition, Surrounding around, bool unicode, size_t failure) :
		vector{{}, failure}, substance{endPosition, around}, utf8LineEnds(unicode ? LineEndType::Unicode : LineEndType::Default) {}

	void InsertLine(Sci::Line line, Sci::Position position, bool atLineStart) {
		plv->Record({Operation::Insert, line, {position}, atLineStart});
	}
	void RemoveLine(Sci::Line line) {
		plv->Record({Operation::Remove, line, {}, false});
	}

	template <bool ported>
	void Run(Sci::Position position, std::string_view input, bool atLineStart, bool simpleInsertion) {
		const auto insertLength = static_cast<Sci::Position>(input.size());
		const auto *s = input.data();
		Sci::Line lineInsert = 7;
		unsigned char chBeforePrev = substance.around.before;
		unsigned char chPrev = substance.around.previous;
		const unsigned char chAfter = substance.around.after;
		if constexpr (ported) {
#include "notex_cell_insert_lines_adapter.inc"
			result = {lineStart, lineInsert, simpleInsertion};
		} else {
#include "notex_reference_cell_insert_lines.inc"
			result = {lineStart, lineInsert, simpleInsertion};
		}
	}
};

template <bool ported>
bool Run(CellBuffer &cells, Sci::Position position, std::string_view text, bool atLineStart, bool simple) {
	try {
		cells.Run<ported>(position, text, atLineStart, simple);
		return false;
	} catch (const std::runtime_error &error) {
		return std::string_view(error.what()) == "injected insertion replay failure";
	}
}

bool CompareCase(Sci::Position position, std::string_view text, Surrounding around, bool unicode,
	bool atLineStart, bool simple, size_t failure = static_cast<size_t>(-1)) {
	const Sci::Position endPosition = position + text.size();
	CellBuffer original(endPosition, around, unicode, failure);
	CellBuffer migrated(endPosition, around, unicode, failure);
	const bool originalThrew = Run<false>(original, position, text, atLineStart, simple);
	const bool migratedThrew = Run<true>(migrated, position, text, atLineStart, simple);
	return originalThrew == migratedThrew && original.result == migrated.result && original.vector.events == migrated.vector.events;
}

bool Compare() {
	constexpr std::string_view samples[] = {"\r\n", "\r", "\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9",
		"\xf0\x9f\x91\x8b", "\xe2\x80", "\xa8", "\xc2", "\x85", "x", std::string_view("\0", 1)};
	constexpr Surrounding contexts[] = {{0, 0, 0, 0}, {0, '\r', '\n', 'X'}, {0xe2, 0x80, 0xa8, 0},
		{0, 0xe2, 0x80, 0xa9}, {0, 0xc2, 0x85, 'x'}, {0, 'z', 0xc2, 0x85}, {0xe2, 0x80, 0xe2, 0x80},
		{0, '\r', 0xe2, 0x80}, {'x', 'y', '\n', 'z'}, {0, 0, 0x80, 0xa9}};

	uint32_t random = 0x3497ec25;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 1024; ++sample) {
		std::string text;
		if (sample % 31 == 0)
			text = std::string(255, '\n') + "\r\n\xe2\x80\xa8";
		for (size_t item = 0; item < 1 + sample % 73; ++item) {
			if (item % 3 || sample < 24)
				text += samples[next() % (sizeof(samples) / sizeof(samples[0]))];
			else
				text += static_cast<char>(next());
		}
		for (const auto &context : contexts) {
			for (const bool unicode : {false, true}) {
				if (!CompareCase(sample % 113, text, context, unicode, sample % 2, sample % 3)) {
					std::fprintf(stderr, "Insertion line replay differed on sample=%zu Unicode=%d\n", sample, unicode);
					return false;
				}
			}
		}
	}
	const std::string longer = std::string(255, '\n') + "\r\n\xe2\x80\xa8\r";
	for (size_t failure = 0; failure < 8; ++failure) {
		if (!CompareCase(6, longer, contexts[1], true, true, true, failure))
			return false;
	}
	return true;
}

}

extern "C" bool notex_compare_cell_insert_lines_reference() {
	return NotexCellInsertLinesReference::Compare();
}
