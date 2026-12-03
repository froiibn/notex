// Compare exact fold highlight ranges and callback order against original Scintilla.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Position.h"

namespace NotexFoldHighlightReference {

using namespace Scintilla;

struct HighlightDelimiter {
	Sci::Line begin = 91;
	Sci::Line end = 92;
	Sci::Line before = 93;
	Sci::Line after = 94;
	void Clear() noexcept { Set(-1,-1,-1,-1); }
	void Set(Sci::Line start, Sci::Line finish, Sci::Line repaintBefore, Sci::Line repaintAfter) noexcept {
		begin = start;
		end = finish;
		before = repaintBefore;
		after = repaintAfter;
	}
	bool Equals(const HighlightDelimiter &other) const noexcept {
		return begin == other.begin && end == other.end && before == other.before && after == other.after;
	}
};

using Level = int (*)(void *, Sci::Line) noexcept;
using Parent = Sci::Line (*)(void *, Sci::Line) noexcept;
using LastChild = bool (*)(void *, Sci::Line, Sci::Line, Sci::Line *) noexcept;
extern "C" HighlightDelimiter notex_document_fold_highlight(void *, Level, Parent, LastChild,
	Sci::Line, Sci::Line) noexcept;

enum class Event { Level, LineStart, EndStyled, StyleThrough, Parent, LinesTotal };
using Trace = std::vector<std::pair<Event, Sci::Position>>;

struct Document {
	std::vector<Sci::Position> starts;
	std::vector<FoldLevel> levels;
	std::vector<FoldLevel> styledLevels;
	Sci::Position endStyled = 0;
	Trace trace;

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
	void EnsureStyledTo(Sci::Position position) {
		trace.emplace_back(Event::StyleThrough, position);
		endStyled = std::max(endStyled, position);
		for (size_t line = 0; line < levels.size() && starts[line] <= endStyled; ++line)
			levels[line] = styledLevels[line];
	}
	Sci::Line GetFoldParent(Sci::Line line) {
		trace.emplace_back(Event::Parent, line);
		const auto level = LevelNumberPart(GetFoldLevel(line));
		while (line > 0) {
			const auto prior = GetFoldLevel(--line);
			if (LevelIsHeader(prior) && LevelNumberPart(prior) < level)
				return line;
		}
		return -1;
	}
	void GetHighlightDelimiters(HighlightDelimiter &highlight, Sci::Line line, Sci::Line lastLine);
	Sci::Line GetLastChild(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine);
};

#include "notex_reference_document_last_child.inc"

#include "notex_reference_document_fold_highlight.inc"

int GetLevel(void *opaque, Sci::Line line) noexcept {
	return static_cast<int>(static_cast<Document *>(opaque)->GetFoldLevel(line));
}

Sci::Line GetParent(void *opaque, Sci::Line line) noexcept {
	return static_cast<Document *>(opaque)->GetFoldParent(line);
}

bool GetLastChild(void *opaque, Sci::Line line, Sci::Line last, Sci::Line *result) noexcept {
	*result = static_cast<Document *>(opaque)->GetLastChild(line, {}, last);
	return true;
}

bool Stop(void *, Sci::Line, Sci::Line, Sci::Line *) noexcept {
	return false;
}

bool CompareAll() {
	Document stop{};
	stop.levels.push_back(static_cast<FoldLevel>(0x2400));
	const HighlightDelimiter clear{-1,-1,-1,-1};
	if (!notex_document_fold_highlight(&stop, GetLevel, GetParent, Stop, 0, 0).Equals(clear))
		return false;

	uint32_t random = 0x6a83c79b;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 7;
	};
	size_t cleared = 0;
	size_t highlighted = 0;
	for (size_t sample = 0; sample < 384; ++sample) {
		Document document;
		const Sci::Line lines = sample % 21 == 1 ? 300 : 1 + sample % 83;
		for (Sci::Line line = 0; line < lines; ++line) {
			document.starts.push_back(document.starts.empty() ? 0 : document.starts.back() + 1 + next() % 48);
			const int flags = (next() % 4 == 0 ? 0x1000 : 0) | (next() % 3 == 0 ? 0x2000 : 0);
			const int levels = 0x400 + static_cast<int>(next() % 8) - (sample % 4 == 1 ? 2 : 0);
			document.levels.push_back(static_cast<FoldLevel>(levels | flags));
			const int edited = (sample % 3 == 2 ? levels ^ 1 : levels);
			document.styledLevels.push_back(static_cast<FoldLevel>(edited | flags));
		}
		document.starts.push_back(document.starts.back() + next() % 8);
		for (size_t query = 0; query < 64; ++query) {
			Document original = document;
			original.endStyled = query % 3 ? 0 : document.starts[next() % document.starts.size()];
			Document migrated = original;
			const Sci::Line line = query % 5 == 0 ? 0 : static_cast<Sci::Line>(next() % (lines + 4)) - 2;
			const Sci::Line lastLine = query % 2 ? lines : static_cast<Sci::Line>(next() % (lines + 8)) - 3;
			HighlightDelimiter expected;
			original.GetHighlightDelimiters(expected, line, lastLine);
			const auto actual = notex_document_fold_highlight(&migrated, GetLevel, GetParent, GetLastChild, line, lastLine);
			if (!expected.Equals(actual) || original.trace != migrated.trace || original.levels != migrated.levels ||
				original.endStyled != migrated.endStyled) {
				std::fprintf(stderr, "Fold highlight differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
			if (expected.begin == -1)
				++cleared;
			else
				++highlighted;
		}
	}
	return cleared > 500 && highlighted > 500;
}

}

extern "C" bool notex_compare_document_fold_highlight_reference() {
	return NotexFoldHighlightReference::CompareAll();
}
