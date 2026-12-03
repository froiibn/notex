// Lexilla adapter for the Rust Apache Configuration lexer.
// Original by Ahmad Zawawi, copyright 1998-2001 by Neil Hodgson.
// See ../../lexilla/License.txt.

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
void notex_conf_lex(Accessor *accessor, Sci_Position start, Sci_Position end, WordList *const *words);

unsigned char notex_conf_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_conf_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

void notex_conf_style(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(static_cast<Sci_PositionU>(end), style);
}

int notex_conf_word(WordList *const *words, const char *word) {
	if (words[0]->InList(word))
		return SCE_CONF_DIRECTIVE;
	if (words[1]->InList(word))
		return SCE_CONF_PARAMETER;
	return SCE_CONF_DEFAULT;
}
}

namespace {
void LexConf(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length <= 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	notex_conf_lex(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length, words);
}

const char *const wordLists[] = {"Directives", "Parameters", nullptr};
}

extern const LexerModule lmConf(SCLEX_CONF, LexConf, "conf", nullptr, wordLists);
