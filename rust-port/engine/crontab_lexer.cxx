// Lexilla adapter for nnCrontab. See ../../lexilla/License.txt.
// Original lexer copyright 1998–2001 by Neil Hodgson.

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
void notex_crontab_lex(Accessor *accessor, WordList *const *words, Sci_Position start, Sci_Position end);

unsigned char notex_crontab_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_crontab_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

void notex_crontab_style(Accessor *accessor, Sci_Position end, int style) {
	const auto last = std::min(end, accessor->Length() - 1);
	if (last >= 0 && static_cast<Sci_PositionU>(last) >= accessor->GetStartSegment())
		accessor->ColourTo(static_cast<Sci_PositionU>(last), style);
}

int notex_crontab_word(WordList *const *words, const char *word) {
	constexpr int styles[] = {SCE_NNCRONTAB_SECTION, SCE_NNCRONTAB_KEYWORD, SCE_NNCRONTAB_MODIFIER};
	for (int slot = 0; slot < 3; ++slot)
		if (words[slot]->InList(word))
			return styles[slot];
	return SCE_NNCRONTAB_DEFAULT;
}
}

namespace {
void LexCrontab(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_crontab_lex(&accessor, words, first, first + length);
}

const char *const descriptions[] = {
	"Section keywords and Forth words", "nnCrontab keywords", "Modifiers", nullptr
};
}

extern const LexerModule lmNncrontab(SCLEX_NNCRONTAB, LexCrontab, "nncrontab", nullptr, descriptions);
