// Lexilla adapter for Finder results. Copyright Neil Hodgson and Don HO.
// See the repository GPL license and lexilla/License.txt.

#include <algorithm>
#include <cassert>
#include <cstdio>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "LexAccessor.h"
#include "PropSetSimple.h"
#include "Accessor.h"
#include "WordList.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_search_result_lex(Accessor *, const SearchResultMarkings *, Sci_Position, Sci_Position,
	Sci_Position);
void notex_search_result_fold(Accessor *, Sci_Position, Sci_Position, bool);

unsigned char notex_search_result_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

void notex_search_result_paint(Accessor *accessor, Sci_Position position, int style) {
	accessor->ColourTo(position, style);
}

Sci_Position notex_search_result_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_search_result_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

int notex_search_result_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_search_result_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

Sci_Position notex_search_result_mark_count(const SearchResultMarkings *markings, Sci_Position line) {
	if (line < 0 || line >= markings->_length)
		return -1;
	const auto count = markings->_markings[line]._segmentPostions.size();
	return static_cast<Sci_Position>(std::min<size_t>(count, SC_SEARCHRESULT_LINEBUFFERMAXLENGTH - 1));
}

void notex_search_result_mark(const SearchResultMarkings *markings, Sci_Position line, Sci_Position index,
	Sci_Position *first, Sci_Position *last) {
	const auto &mark = markings->_markings[line]._segmentPostions[index];
	*first = mark.first;
	*last = mark.second;
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexSearchResult(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const char *property = accessor.pprops->Get("@MarkingsStruct");
	void *address = nullptr;
	if (!property || !*property || std::sscanf(property, "%p", &address) != 1)
		return;
	const auto *markings = static_cast<const SearchResultMarkings *>(address);
	if (!markings || !markings->_markings)
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_search_result_lex(&accessor, markings, first, first + length, SC_SEARCHRESULT_LINEBUFFERMAXLENGTH - 1);
}

void FoldSearchResult(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_search_result_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {nullptr};
}

extern const LexerModule lmSearchResult(SCLEX_SEARCHRESULT, LexSearchResult, "searchResult", FoldSearchResult, descriptions);
