// Compare original split-lines offsets, native insertions and target adjustments.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#include "Position.h"

namespace NotexSplitLinesReference {

#include "notex_editor_lines_split_bridge.inc"

enum class Event { ReadWrap, Insert, InsertSize, TargetUpdate };
using Trace = std::vector<std::pair<Event, Sci::Position>>;

struct LineLayout {
	std::vector<int> starts;
	int lines;
	Trace *trace;
	int LineStart(int subLine) const noexcept {
		trace->emplace_back(Event::ReadWrap, subLine);
		return starts[subLine];
	}
};

struct EndPosition {
	Trace *trace;
	Sci::Position end = 0;
	void Add(Sci::Position length) {
		trace->emplace_back(Event::TargetUpdate, length);
		end += length;
	}
};

struct TargetRange {
	EndPosition end;
};

struct Document {
	LineLayout *layout;
	Trace *trace;
	int mode;
	int inserts = 0;
	Sci::Position InsertString(Sci::Position position, std::string_view eol) {
		trace->emplace_back(Event::Insert, position);
		trace->emplace_back(Event::InsertSize, eol.size());
		++inserts;
		if (mode == 6 && inserts == 2)
			throw std::runtime_error("reentrant insert");
		if (mode == 1 && inserts % 4 == 0)
			return 0;
		if (mode == 2 && inserts % 3 == 0)
			return eol.size() + 2;
		if (mode == 3 && inserts % 5 == 0)
			layout->lines = std::max(1, layout->lines - 2);
		if (mode == 4 && inserts % 3 == 0)
			layout->lines = std::min(layout->lines + 2, static_cast<int>(layout->starts.size()));
		if (mode == 5 && inserts + 1 < layout->lines)
			layout->starts[inserts + 1] += inserts % 4;
		return eol.size();
	}
};

struct Editor {
	Document *pdoc;
	TargetRange targetRange;
	void Original(LineLayout *ll, Sci::Position posLineStart, std::string_view eol) {
#include "notex_reference_editor_lines_split.inc"
	}
	void Migrated(LineLayout *ll, Sci::Position posLineStart, std::string_view eol) {
#include "notex_editor_lines_split_loop.inc"
	}
};

bool Compare(const std::vector<int> &starts, int lines, Sci::Position position, std::string_view eol, int mode) {
	Trace original;
	Trace actual;
	LineLayout originalLayout{starts, lines, &original};
	LineLayout actualLayout{starts, lines, &actual};
	Document originalDoc{&originalLayout, &original, mode};
	Document actualDoc{&actualLayout, &actual, mode};
	Editor old{&originalDoc, {{&original, position}}};
	Editor migrated{&actualDoc, {{&actual, position}}};
	bool originalThrow = false;
	bool actualThrow = false;
	try { old.Original(&originalLayout, position, eol); } catch (const std::runtime_error &) { originalThrow = true; }
	try { migrated.Migrated(&actualLayout, position, eol); } catch (const std::runtime_error &) { actualThrow = true; }
	return originalThrow == actualThrow && original == actual && originalLayout.lines == actualLayout.lines &&
		originalLayout.starts == actualLayout.starts && old.targetRange.end.end == migrated.targetRange.end.end;
}

bool CompareAll() {
	if (!Compare({0,5,8,11},4,8191,"\r\n",6))
		return false;
	uint32_t random = 0x76bbf0c1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	const std::string_view eols[] = {"\r\n","\r","\n"};
	for (size_t sample = 0; sample < 512; ++sample) {
		std::vector<int> starts{0};
		for (size_t i = 0; i < sample % 81; ++i)
			starts.push_back(starts.back() + 1 + next() % 47);
		for (size_t query = 0; query < 64; ++query) {
			const int lines = 1 + next() % starts.size();
			const auto position = static_cast<Sci::Position>(next() % 131073);
			if (!Compare(starts, lines, position, eols[query % 3], query % 7)) {
				std::fprintf(stderr, "LinesSplit differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_lines_split_reference() {
	return NotexSplitLinesReference::CompareAll();
}
