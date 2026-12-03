// Lexilla adapter for Bullant. See ../../lexilla/License.txt.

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
void notex_bullant_lex(Accessor *accessor, Sci_Position start, Sci_Position end, int style, WordList *words, bool fold);

unsigned char notex_bullant_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_bullant_lead_byte(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

Sci_Position notex_bullant_segment(Accessor *accessor) {
	return static_cast<Sci_Position>(accessor->GetStartSegment());
}

Sci_Position notex_bullant_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_bullant_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_bullant_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

void notex_bullant_paint(Accessor *accessor, Sci_Position end, int style) {
	if (static_cast<Sci_PositionU>(end) > accessor->GetStartSegment())
		accessor->ColourTo(static_cast<Sci_PositionU>(end - 1), style);
}

bool notex_bullant_keyword(WordList *words, const unsigned char *word) {
	return words->InList(reinterpret_cast<const char *>(word));
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexBULLANT(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_bullant_lex(&accessor, first, first + length, style, words[0],
		accessor.GetPropertyInt("fold") != 0);
}

const char *const descriptions[] = {"Keywords", nullptr};
}

extern const LexerModule lmBullant(SCLEX_BULLANT, LexBULLANT, "bullant", nullptr, descriptions);
