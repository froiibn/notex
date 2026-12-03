// Compare the original Scintilla transpose mutation sequence and final caret.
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

namespace NotexLineTransposeReference {

#include "notex_editor_line_transpose_bridge.inc"

enum class Kind { Start, End, Read, Delete, Insert };
struct Event {
	Kind kind;
	Sci::Position position;
	Sci::Position size;
	std::string bytes;
	bool operator==(const Event &other) const {
		return kind == other.kind && position == other.position && size == other.size && bytes == other.bytes;
	}
};

struct Document {
	std::string bytes;
	std::vector<Event> trace;
	int mode = 0;
	int edits = 0;

	size_t EolWidth(size_t position) const noexcept {
		const std::string_view suffix(bytes.data() + position, bytes.size() - position);
		if (suffix.substr(0,2) == "\r\n")
			return 2;
		if (suffix.front() == '\r' || suffix.front() == '\n')
			return 1;
		return 0;
	}
	std::vector<std::pair<Sci::Position,Sci::Position>> Lines() const {
		std::vector<std::pair<Sci::Position,Sci::Position>> lines;
		Sci::Position start = 0;
		for (size_t i = 0; i < bytes.size();) {
			const auto width = EolWidth(i);
			if (width)
				lines.emplace_back(start, i);
			i += std::max<size_t>(1,width);
			if (width)
				start = i;
		}
		lines.emplace_back(start,bytes.size());
		return lines;
	}
	Sci::Position LineStart(Sci::Line line) {
		trace.push_back({Kind::Start,line,0,{}});
		const auto lines = Lines();
		return line < 0 ? 0 : static_cast<size_t>(line) < lines.size() ? lines[line].first : bytes.size();
	}
	Sci::Position LineEnd(Sci::Line line) {
		trace.push_back({Kind::End,line,0,{}});
		const auto lines = Lines();
		return line < 0 ? -1 : static_cast<size_t>(line) < lines.size() ? lines[line].second : bytes.size();
	}
	bool DeleteChars(Sci::Position position, Sci::Position length) {
		trace.push_back({Kind::Delete,position,length,{}});
		++edits;
		if (mode == 6)
			throw std::runtime_error("delete");
		if (mode == 1 || (mode == 2 && edits % 7 == 0) || position < 0 || position + length > static_cast<Sci::Position>(bytes.size()))
			return false;
		bytes.erase(position,length);
		return true;
	}
	Sci::Position InsertString(Sci::Position position, std::string_view value) {
		trace.push_back({Kind::Insert,position,static_cast<Sci::Position>(value.size()),std::string(value)});
		++edits;
		if (mode == 7)
			throw std::runtime_error("insert");
		if (mode == 1 || (mode == 4 && edits % 3 == 0) || value.empty())
			return 0;
		if (position < 0 || static_cast<size_t>(position) > bytes.size())
			throw std::runtime_error("outside");
		if (mode == 3 && edits % 3 == 0)
			value = "\t+";
		bytes.insert(position,value);
		return value.size();
	}
};

struct Editor {
	Document *pdoc;
	Sci::Position Original(Sci::Position startPrevious,Sci::Position startCurrent,
		const std::string &linePrevious,const std::string &lineCurrent) {
#include "notex_reference_editor_line_transpose.inc"
		return startCurrent;
	}
	Sci::Position Migrated(Sci::Position startPrevious,Sci::Position startCurrent,
		const std::string &linePrevious,const std::string &lineCurrent) {
#include "notex_editor_line_transpose_loop.inc"
		return startCurrent;
	}
};

bool Compare(std::string_view text,size_t line,int mode) {
	Document original{std::string(text),{},mode};
	Document actual = original;
	const auto lines = original.Lines();
	const auto previous = lines[line - 1];
	const auto current = lines[line];
	const std::string previousText = original.bytes.substr(previous.first,previous.second - previous.first);
	const std::string currentText = original.bytes.substr(current.first,current.second - current.first);
	Editor old{&original};
	Editor migrated{&actual};
	bool originalThrow = false;
	bool actualThrow = false;
	Sci::Position expected = -1;
	Sci::Position result = -1;
	try {
		expected = old.Original(previous.first,current.first,previousText,currentText);
	} catch (const std::runtime_error &) {
		originalThrow = true;
	}
	try {
		result = migrated.Migrated(previous.first,current.first,previousText,currentText);
	} catch (const std::runtime_error &) {
		actualThrow = true;
	}
	return originalThrow == actualThrow && expected == result && original.bytes == actual.bytes &&
		original.trace == actual.trace;
}

bool CompareAll() {
	for (int mode : {0,3,4,6,7}) {
		if (!Compare("first\r\nsecond\rthird\n",2,mode))
			return false;
	}
	uint32_t random = 0x1823061e;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 7;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string bytes = "\r\n\rfirst\nsecond";
		bytes += '\0';
		for (size_t i = 0; i < sample % 81; ++i) {
			const auto value = next();
			bytes += value % 6 == 0 ? '\r' : value % 6 == 1 ? '\n' : static_cast<char>(value);
		}
		const Document document{bytes,{},0};
		const size_t lines = document.Lines().size();
		for (size_t query = 0; query < 64; ++query) {
			const auto line = 1 + next() % (lines - 1);
			if (!Compare(bytes,line,query % 8)) {
				std::fprintf(stderr, "LineTranspose differs sample=%zu query=%zu\n",sample,query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_line_transpose_reference() {
	return NotexLineTransposeReference::CompareAll();
}
