// Compare fold children and styling order against the original Scintilla method.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Position.h"

namespace NotexLastChildReference {

using namespace Scintilla;

using ReadLevel = int (*)(void *, Sci::Line) noexcept;
using Style = int (*)(void *, Sci::Line, Sci::Line) noexcept;
extern "C" Sci::Line notex_document_last_child(void *, ReadLevel, Style,
	Sci::Line, int, Sci::Line, Sci::Line) noexcept;

enum class Event { Level, LineStart, EndStyled, StyleThrough, NestedResult, LinesTotal };
using Trace = std::vector<std::pair<Event, Sci::Position>>;

struct Document {
	std::vector<Sci::Position> starts;
	std::vector<FoldLevel> levels;
	std::vector<FoldLevel> styledLevels;
	Sci::Position endStyled = 0;
	Trace trace;
	bool migrated = false;
	bool reenterOnStyle = false;

	Sci::Line LinesTotal() {
		trace.emplace_back(Event::LinesTotal, static_cast<Sci::Line>(levels.size()));
		return static_cast<Sci::Line>(levels.size());
	}
	FoldLevel GetFoldLevel(Sci::Line line) {
		trace.emplace_back(Event::Level, line);
		return line >= 0 && static_cast<size_t>(line) < levels.size() ? levels[line] : FoldLevel::Base;
	}
	Sci::Position LineStart(Sci::Line line) {
		trace.emplace_back(Event::LineStart, line);
		return starts[std::clamp<Sci::Line>(line, 0, starts.size()-1)];
	}
	Sci::Position GetEndStyled() {
		trace.emplace_back(Event::EndStyled, endStyled);
		return endStyled;
	}
	void EnsureStyledTo(Sci::Position position);
	Sci::Line GetLastChild(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine);
};

#include "notex_reference_document_last_child.inc"

int GetLevel(void *opaque, Sci::Line line) noexcept {
	return static_cast<int>(static_cast<Document *>(opaque)->GetFoldLevel(line));
}

int StyleThrough(void *opaque, Sci::Line child, Sci::Line budget) noexcept {
	auto &document = *static_cast<Document *>(opaque);
	const auto position = document.LineStart(child + 2);
	if (position <= document.GetEndStyled())
		return 0;
	document.EnsureStyledTo(document.LineStart(child + budget + 1));
	return 1;
}

int StopStyle(void *opaque, Sci::Line, Sci::Line) noexcept {
	++*static_cast<int *>(opaque);
	return -1;
}

int UnexpectedLevel(void *, Sci::Line) noexcept {
	return 0;
}

Sci::Line LastChild(Document &document, Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {
	if (!document.migrated)
		return document.GetLastChild(parent, level, lastLine);
	const FoldLevel start = level ? *level : document.GetFoldLevel(parent);
	const Sci::Line maxLine = document.LinesTotal() - 1;
	return notex_document_last_child(&document, GetLevel, StyleThrough, parent, static_cast<int>(start), maxLine, lastLine);
}

void Document::EnsureStyledTo(Sci::Position position) {
	trace.emplace_back(Event::StyleThrough, position);
	endStyled = std::max(endStyled, position);
	for (size_t line = 0; line < levels.size() && starts[line] <= endStyled; ++line)
		levels[line] = styledLevels[line];
	if (reenterOnStyle) {
		reenterOnStyle = false;
		const auto nested = LastChild(*this, 0, FoldLevel::Base, 3);
		trace.emplace_back(Event::NestedResult, nested);
	}
}

bool CompareAll() {
	int stopped = 0;
	if (notex_document_last_child(&stopped, UnexpectedLevel, StopStyle, 0, 0x400, 20, -1) != 0 || stopped != 1)
		return false;

	uint32_t random = 0xb2e11851;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 7;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		Document document;
		const Sci::Line lines = sample % 21 == 1 ? 1150 : 1 + sample % 83;
		const bool unbalanced = sample % 3 == 1;
		for (Sci::Line line = 0; line < lines; ++line) {
			document.starts.push_back(document.starts.empty() ? 0 : document.starts.back() + 1 + next() % 48);
			const int flags = (next() % 5 == 0 ? 0x1000 : 0) | (next() % 3 == 0 ? 0x2000 : 0);
			const int numbers = 0x400 + static_cast<int>(unbalanced ? (line == 0 ? 0 : 1 + next() % 5) : next() % 7);
			document.levels.push_back(sample % 2 ? static_cast<FoldLevel>(numbers | flags) : FoldLevel::Base);
			document.styledLevels.push_back(static_cast<FoldLevel>(numbers | flags));
		}
		document.starts.push_back(document.starts.back() + next() % 8);
		for (size_t query = 0; query < 64; ++query) {
			Document original = document;
			original.reenterOnStyle = query % 23 == 0;
			original.endStyled = query % 3 ? 0 : document.starts[next() % document.starts.size()];
			Document actual = original;
			actual.migrated = true;
			const Sci::Line parent = query % 5 == 0 ? 0 : static_cast<Sci::Line>(next() % (lines + 4)) - 2;
			const Sci::Line lastLine = query % 2 ? -1 : static_cast<Sci::Line>(next() % (lines + 8)) - 3;
			const std::optional<FoldLevel> level = query % 3 ?
				std::nullopt : std::optional(static_cast<FoldLevel>((0x400 + next() % 5) | 0x2000));
			const auto expected = LastChild(original, parent, level, lastLine);
			const auto migrated = LastChild(actual, parent, level, lastLine);
			if (expected != migrated || original.trace != actual.trace || original.levels != actual.levels ||
				original.endStyled != actual.endStyled) {
				std::fprintf(stderr, "Fold descendant differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_last_child_reference() {
	return NotexLastChildReference::CompareAll();
}
