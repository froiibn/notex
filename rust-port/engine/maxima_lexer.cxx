// Lexilla adapter for the Rust Maxima lexer. See ../../lexilla/License.txt.
// Original lexer copyright 2018 by Gunter Koenigsmann, based on the Lisp
// lexer by Alexey Yutkin and Neil Hodgson.

#include <algorithm>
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
void notex_maxima_lex(Accessor *accessor, Sci_Position start, Sci_Position end, int style);

unsigned char notex_maxima_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_maxima_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

void notex_maxima_style(Accessor *accessor, Sci_Position end, int style) {
	// The token loop can finish just beyond its last byte. The document has
	// no style storage beyond its text, even when a partial span allows it.
	const auto last = std::min(end, accessor->Length() - 1);
	if (last >= 0 && static_cast<Sci_PositionU>(last) >= accessor->GetStartSegment())
		accessor->ColourTo(static_cast<Sci_PositionU>(last), style);
}
}

namespace {
void LexMaxima(Sci_PositionU start, Sci_Position length, int style, WordList *[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	notex_maxima_lex(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length, style);
}
}

extern const LexerModule lmMaxima(SCLEX_MAXIMA, LexMaxima, "maxima");
