// Lexilla adapter for SINEX. See ../../lexilla/License.txt.
// Original author Franck Reinquin. Copyright 1998–2002 Neil Hodgson.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_sinex_lex(Accessor *, Sci_Position, Sci_Position);
void notex_sinex_fold(Accessor *, Sci_Position, Sci_Position, bool);

unsigned char notex_sinex_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

void notex_sinex_paint(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(end, style);
}

int notex_sinex_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_sinex_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_sinex_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_sinex_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_sinex_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexSinex(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_sinex_lex(&accessor, first, first + length);
}

void FoldSinex(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_sinex_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.comment") != 0);
}

constexpr const char *descriptions[] = {"SNX", nullptr};
}

extern const LexerModule lmSINEX(SCLEX_SINEX, LexSinex, "sinex", FoldSinex, descriptions);
