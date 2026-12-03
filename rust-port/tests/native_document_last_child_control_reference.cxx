// Compare the actual generated wrapper and its native exception boundary with
// the genuine original Scintilla method, including the complete callback order.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "notex_scintilla_document_last_child_control_ffi.h"

namespace NotexLastChildControlReference {
using namespace Scintilla;
enum class Event { Level, LineStart, EndStyled, StyleThrough, Styled, NestedResult, LinesTotal };
using Trace = std::vector<std::pair<Event, Sci::Position>>;
struct Failure {
	static int copies;
	int token = 714;
	Failure() = default;
	Failure(const Failure &other) : token(other.token) { ++copies; }
};
int Failure::copies = 0;
struct Document {
	std::vector<Sci::Position> starts;
	std::vector<FoldLevel> levels, styledLevels;
	Sci::Position endStyled = 0;
	Trace trace;
	bool migrated = false, reenter = false;
	int failAfter = -1;
	Event failEvent = Event::LineStart;
	std::exception_ptr exception;
	const Failure *thrownIdentity = nullptr;
	void Record(Event event, Sci::Position value) {
		trace.emplace_back(event, value);
		if (event == failEvent && failAfter-- == 0) {
			try { std::rethrow_exception(exception); }
			catch (const Failure &failure) { thrownIdentity = &failure; throw; }
		}
	}
	Sci::Line LinesTotal() { Record(Event::LinesTotal, levels.size()); return levels.size(); }
	FoldLevel GetFoldLevel(Sci::Line line) {
		Record(Event::Level, line);
		return line >= 0 && static_cast<size_t>(line) < levels.size() ? levels[line] : FoldLevel::Base;
	}
	Sci::Position LineStart(Sci::Line line) {
		Record(Event::LineStart, line);
		return starts[std::clamp<Sci::Line>(line, 0, starts.size() - 1)];
	}
	Sci::Position GetEndStyled() { Record(Event::EndStyled, endStyled); return endStyled; }
	void EnsureStyledTo(Sci::Position position);
	Sci::Line GetLastChild(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine);
	Sci::Line Port(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {
#include "notex_scintilla_document_last_child_control_body.inc"
	}
	Sci::Line Query(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {
		return migrated ? Port(parent, level, lastLine) : GetLastChild(parent, level, lastLine);
	}
};

#include "notex_reference_document_last_child.inc"

void Document::EnsureStyledTo(Sci::Position position) {
	Record(Event::StyleThrough, position);
	endStyled = std::max(endStyled, position);
	for (size_t line = 0; line < levels.size() && starts[line] <= endStyled; ++line) levels[line] = styledLevels[line];
	Record(Event::Styled, endStyled);
	if (reenter) {
		reenter = false;
		Record(Event::NestedResult, Query(0, FoldLevel::Base, 3));
	}
}

bool Compare(Document document, Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {
	Document original = document;
	document.migrated = true;
	Sci::Line actual = 0, expected = 0;
	const Failure *actualFailure = nullptr, *expectedFailure = nullptr;
	Failure::copies = 0;
	try { actual = document.Query(parent, level, lastLine); } catch (const Failure &failure) { actualFailure = &failure; }
	const int actualCopies = Failure::copies;
	Failure::copies = 0;
	try { expected = original.Query(parent, level, lastLine); } catch (const Failure &failure) { expectedFailure = &failure; }
	if (actual != expected || static_cast<bool>(actualFailure) != static_cast<bool>(expectedFailure) ||
		actualFailure != document.thrownIdentity || expectedFailure != original.thrownIdentity || actualCopies != Failure::copies || document.trace != original.trace ||
		document.levels != original.levels || document.endStyled != original.endStyled || document.reenter != original.reenter) return false;
	return true;
}
}

extern "C" int notex_compare_document_last_child_control_reference() {
	using namespace NotexLastChildControlReference;
	uint32_t seed = 0x1982abce;
	const auto next = [&] { seed = seed * 1664525U + 1013904223U; return seed >> 7; };
	size_t cases = 0;
	const auto exception = std::make_exception_ptr(Failure{});
	for (size_t sample = 0; sample < 384; ++sample) {
		Document document;
		document.exception = exception;
		const size_t lines = sample % 21 == 1 ? 1150 : sample % 84;
		for (size_t line = 0; line < lines; ++line) {
			document.starts.push_back(document.starts.empty() ? 0 : document.starts.back() + 1 + next() % 48);
			const int flags = (next() % 5 == 0 ? 0x1000 : 0) | (next() % 3 == 0 ? 0x2000 : 0);
			const int number = 0x400 + static_cast<int>(sample % 3 == 1 ? (line == 0 ? 0 : 1 + next() % 5) : next() % 7);
			document.levels.push_back(sample % 2 ? static_cast<FoldLevel>(number | flags) : FoldLevel::Base);
			document.styledLevels.push_back(static_cast<FoldLevel>(number | flags));
		}
		document.starts.push_back(document.starts.empty() ? 0 : document.starts.back() + next() % 8);
		for (size_t query = 0; query < 64; ++query) {
			document.reenter = query % 23 == 0;
			document.endStyled = query % 3 ? 0 : document.starts[next() % document.starts.size()];
			const Sci::Line parent = query % 5 ? static_cast<Sci::Line>(next() % (lines + 4)) - 2 : 0;
			const Sci::Line last = query % 2 ? -1 : static_cast<Sci::Line>(next() % (lines + 8)) - 3;
			const std::optional<FoldLevel> level = query % 3 ? std::nullopt : std::optional(static_cast<FoldLevel>((0x400 + next() % 5) | 0x2000));
			if (!Compare(document, parent, level, last)) return 1;
			++cases;
			if (query < 8) for (Event event : {Event::LineStart, Event::StyleThrough, Event::Styled}) for (int after = 0; after < 4; ++after) {
				auto failureCase = document;
				failureCase.failAfter = after;
				failureCase.failEvent = event;
				if (!Compare(failureCase, parent, level, last)) return 2;
				++cases;
			}
		}
	}
	std::printf("GetLastChild original-method full scheduling/lazy fallback/exception identity/reentry sessions passed: %zu\n", cases);
	return 0;
}
#ifdef NOTEX_LAST_CHILD_CONTROL_STANDALONE
extern "C" bool notex_compare_document_last_child_reference();
int main() {
	if (!notex_compare_document_last_child_reference()) return 3;
	return notex_compare_document_last_child_control_reference();
}
#endif
