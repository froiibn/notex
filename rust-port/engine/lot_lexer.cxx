// Lexilla adapter for MPT LOT logs. See ../../lexilla/License.txt.
// Original lexer copyright 2003 by Marius Gheorghe.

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
void notex_lot_lex(Accessor *accessor, Sci_Position start, Sci_Position end);
void notex_lot_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact);

unsigned char notex_lot_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

void notex_lot_style(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(static_cast<Sci_PositionU>(end), style);
}

int notex_lot_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_lot_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_lot_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_lot_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexLot(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_lot_lex(&accessor, first, first + length);
}

void FoldLot(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_lot_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 0) != 0);
}

const char *const descriptions[] = {nullptr};
}

extern const LexerModule lmLot(SCLEX_LOT, LexLot, "lot", FoldLot, descriptions);
