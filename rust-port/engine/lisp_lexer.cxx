// Lexilla adapter for Lisp. See ../../lexilla/License.txt.
// Original author Alexey Yutkin. Copyright 1998–2001 Neil Hodgson.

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
void notex_lisp_lex(Accessor *accessor, Sci_Position start, Sci_Position end, int style, WordList *const *words);
void notex_lisp_fold(Accessor *accessor, Sci_Position start, Sci_Position end);

unsigned char notex_lisp_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_lisp_lead_byte(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

Sci_Position notex_lisp_segment(Accessor *accessor) {
	return static_cast<Sci_Position>(accessor->GetStartSegment());
}

int notex_lisp_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_lisp_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_lisp_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_lisp_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

void notex_lisp_paint(Accessor *accessor, Sci_Position end, int style) {
	if (static_cast<Sci_PositionU>(end) > accessor->GetStartSegment())
		accessor->ColourTo(static_cast<Sci_PositionU>(end - 1), style);
}

bool notex_lisp_keyword(WordList *const *words, const unsigned char *word, size_t slot) {
	return words[slot]->InList(reinterpret_cast<const char *>(word));
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexLISP(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_lisp_lex(&accessor, first, first + length, style, words);
}

void FoldLISP(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_lisp_fold(&accessor, first, first + length);
}

const char *const descriptions[] = {"Functions and special operators", "Keywords", nullptr};
}

extern const LexerModule lmLISP(SCLEX_LISP, LexLISP, "lisp", FoldLISP, descriptions);


