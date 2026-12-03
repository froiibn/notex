// Compare original join-lines edits, dynamic target range and native callback order.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "Position.h"

namespace NotexJoinLinesReference {

struct Position {
	Sci::Position value;
	Sci::Position PositionValue() const noexcept { return value; }
	void Add(Sci::Position difference) noexcept { value += difference; }
};

struct SelectionPosition : Position {
	using Position::PositionValue;
	Sci::Position Position() const noexcept { return PositionValue(); }
};

struct TargetRange {
	SelectionPosition start;
	SelectionPosition end;
};

enum class Kind { Gate, Begin, End, LineFromPosition, LineEnd, Read, Width, Delete, Insert };
using Trace = std::vector<std::pair<Kind, Sci::Position>>;

struct Document {
	std::string bytes;
	Trace trace;
	SelectionPosition *targetEnd = nullptr;
	int mode = 0;
	bool unicode = false;
	bool protectedRange = false;
	size_t edits = 0;

	size_t EndingWidth(Sci::Position position) const noexcept {
		if (position < 0 || static_cast<size_t>(position) >= bytes.size())
			return 0;
		const std::string_view suffix(bytes.data() + position, bytes.size() - position);
		if (suffix.substr(0,2) == "\r\n")
			return 2;
		if (suffix.front() == '\r' || suffix.front() == '\n')
			return 1;
		if (unicode) {
			if (suffix.substr(0,2) == "\xc2\x85")
				return 2;
			if (suffix.substr(0,3) == "\xe2\x80\xa8" || suffix.substr(0,3) == "\xe2\x80\xa9")
				return 3;
		}
		return 0;
	}
	Sci::Line SciLineFromPosition(Sci::Position position) {
		trace.emplace_back(Kind::LineFromPosition, position);
		Sci::Line line = 0;
		for (Sci::Position i = 0; i < position && static_cast<size_t>(i) < bytes.size();) {
			const auto width = EndingWidth(i);
			i += std::max<size_t>(1, width);
			if (width && i <= position)
				++line;
		}
		return line;
	}
	Sci::Position LineEnd(Sci::Line line) {
		trace.emplace_back(Kind::LineEnd, line);
		if (mode == 6)
			throw std::runtime_error("line-end");
		for (Sci::Position i = 0; static_cast<size_t>(i) < bytes.size();) {
			const auto width = EndingWidth(i);
			if (width && line-- == 0)
				return i;
			i += std::max<size_t>(1, width);
		}
		return bytes.size();
	}
	char CharAt(Sci::Position position) {
		trace.emplace_back(Kind::Read, position);
		return position >= 0 && static_cast<size_t>(position) < bytes.size() ? bytes[position] : 0;
	}
	Sci::Position LenChar(Sci::Position position) {
		trace.emplace_back(Kind::Width, position);
		return std::max<size_t>(1, EndingWidth(position));
	}
	void DeleteChars(Sci::Position position, Sci::Position width) {
		trace.emplace_back(Kind::Delete, position);
		trace.emplace_back(Kind::Delete, width);
		if (mode != 1 && static_cast<size_t>(position) < bytes.size())
			bytes.erase(position, width);
		if (mode == 4 && edits % 3 == 0)
			targetEnd->Add(-1);
		++edits;
	}
	Sci::Position InsertString(Sci::Position position, const char *text, size_t length) {
		trace.emplace_back(Kind::Insert, position);
		trace.emplace_back(Kind::Insert, length);
		if (mode == 5)
			throw std::runtime_error("insert");
		if (mode == 1 || (mode == 2 && edits % 3 == 0))
			return 0;
		std::string_view inserted(text, length);
		if (mode == 3 && edits % 5 == 0)
			inserted = " + ";
		bytes.insert(position, inserted);
		return inserted.size();
	}
};

struct UndoGroup {
	Document &document;
	explicit UndoGroup(Document *document_) : document(*document_) { document.trace.emplace_back(Kind::Begin, 0); }
	~UndoGroup() { document.trace.emplace_back(Kind::End, 0); }
};

struct Editor {
	Document *pdoc;
	TargetRange targetRange;
	bool RangeContainsProtected(Sci::Position start, Sci::Position end) {
		pdoc->trace.emplace_back(Kind::Gate, start);
		pdoc->trace.emplace_back(Kind::Gate, end);
		return pdoc->protectedRange;
	}
	void LinesJoin();
	void LinesJoinPort();
};

#include "notex_reference_editor_lines_join.inc"
#include "notex_editor_lines_join_bridge.inc"

bool Compare(std::string_view bytes, Sci::Position start, Sci::Position end, int mode, bool unicode, bool protectedRange) {
	Document original{std::string(bytes), {}, nullptr, mode, unicode, protectedRange, 0};
	Document actual = original;
	Editor old{&original, {{{start}}, {{end}}}};
	Editor migrated{&actual, {{{start}}, {{end}}}};
	original.targetEnd = &old.targetRange.end;
	actual.targetEnd = &migrated.targetRange.end;
	bool originalThrow = false;
	bool actualThrow = false;
	try { old.LinesJoin(); } catch (const std::runtime_error &) { originalThrow = true; }
	try { migrated.LinesJoinPort(); } catch (const std::runtime_error &) { actualThrow = true; }
	return originalThrow == actualThrow && original.bytes == actual.bytes && original.trace == actual.trace &&
		old.targetRange.end.Position() == migrated.targetRange.end.Position();
}

bool CompareAll() {
	if (!Compare("first\r\nsecond",0,12,5,false,false) || !Compare("first\r\nsecond",0,12,6,false,false))
		return false;
	uint32_t random = 0x65eabdf1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string bytes;
		if (sample != 0) {
			bytes = "\r\n A \rB\nC\xc2\x85X\xe2\x80\xa8Y\xe2\x80\xa9Z";
			bytes += '\0';
			for (size_t i = 0; i < sample % 53; ++i) {
				const auto value = next();
				bytes += value % 5 == 0 ? '\r' : value % 5 == 1 ? '\n' : static_cast<char>(value);
			}
		}
		for (size_t query = 0; query < 64; ++query) {
			const auto start = static_cast<Sci::Position>(next() % (bytes.size() + 1));
			const auto end = static_cast<Sci::Position>(query % 7 == 0 ? bytes.size() : next() % (bytes.size() + 1));
			if (!Compare(bytes, start, end, query % 5, sample % 3 != 0, query % 17 == 1)) {
				std::fprintf(stderr, "LinesJoin differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_lines_join_reference() {
	return NotexJoinLinesReference::CompareAll();
}
