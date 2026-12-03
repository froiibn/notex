// Lexilla adapter for OPAL. See ../../lexilla/License.txt.
// Original author Sebastian Pipping.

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
void notex_opal_lex(Accessor *accessor, WordList *const *words, Sci_Position start, Sci_Position end, int style);

unsigned char notex_opal_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

void notex_opal_paint(Accessor *accessor, Sci_Position position, int style) {
	accessor->ColourTo(position, style);
}

void notex_opal_segment(Accessor *accessor, Sci_Position position) {
	accessor->StartSegment(position);
}

int notex_opal_word(WordList *const *words, const unsigned char *token) {
	const auto word = reinterpret_cast<const char *>(token);
	if (words[0]->InList(word))
		return SCE_OPAL_KEYWORD;
	if (words[1]->InList(word))
		return SCE_OPAL_SORT;
	return SCE_OPAL_DEFAULT;
}
}

namespace {
void LexOpal(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_opal_lex(&accessor, words, first, first + length, style);
}

constexpr const char *descriptions[] = {"Keywords", "Sorts", nullptr};
}

extern const LexerModule lmOpal(SCLEX_OPAL, LexOpal, "opal", nullptr, descriptions);
