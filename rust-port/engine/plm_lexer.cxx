// Lexilla adapter for PL/M. See ../../lexilla/License.txt.
// Original copyright 1990–2007, Scientific Toolworks, Inc. Author Jason Haslam.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_plm_lex(Accessor *accessor, Sci_Position start, Sci_Position end, int style, WordList *words);
void notex_plm_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int style, bool comment, bool compact);

unsigned char notex_plm_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_plm_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_plm_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_plm_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_plm_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

void notex_plm_paint(Accessor *accessor, Sci_Position end, int style) {
	if (static_cast<Sci_PositionU>(end) > accessor->GetStartSegment())
		accessor->ColourTo(static_cast<Sci_PositionU>(end - 1), style);
}

bool notex_plm_keyword(WordList *words, const unsigned char *word) {
	return words->InList(reinterpret_cast<const char *>(word));
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexPLM(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_plm_lex(&accessor, first, first + length, style, words[0]);
}

void FoldPLM(Sci_PositionU start, Sci_Position length, int style, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_plm_fold(&accessor, first, first + length, style,
		accessor.GetPropertyInt("fold.comment") != 0, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

const char *const descriptions[] = {"Keywords", nullptr};
}

extern const LexerModule lmPLM(SCLEX_PLM, LexPLM, "PL/M", FoldPLM, descriptions);


