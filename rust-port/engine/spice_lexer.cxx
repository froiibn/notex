// Lexilla adapter for SPICE.
// Original lexer Copyright 2006 by Fabien Proriol. See ../../lexilla/License.txt.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::StyleContext;
using Lexilla::WordList;

struct SpiceCursor {
	int previous;
	int current;
	int next;
	bool atLineStart;
	bool atLineEnd;
	bool more;
};

namespace {
SpiceCursor Snapshot(const StyleContext &context)
{
	return {context.chPrev, context.ch, context.chNext,
		context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_spice_lex(StyleContext *context, Accessor *styler, SpiceCursor *cursor,
	WordList *const *words, Sci_Position line, bool startsAttribute);

void notex_spice_advance(StyleContext *context, SpiceCursor *cursor, int style)
{
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_spice_state(StyleContext *context, int style, bool paint)
{
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_spice_word(WordList *const *words, const char *word)
{
	constexpr int styles[] = {SCE_SPICE_KEYWORD, SCE_SPICE_KEYWORD2, SCE_SPICE_KEYWORD3};
	for (int slot = 0; slot < 3; ++slot)
		if (words[slot]->InList(word))
			return styles[slot];
	return SCE_SPICE_IDENTIFIER;
}

void notex_spice_set_line(Accessor *styler, Sci_Position line, bool startsAttribute)
{
	styler->SetLineState(line, startsAttribute);
}
}

namespace {
void LexSpice(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler)
{
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	StyleContext context(start, length, style, styler);
	SpiceCursor cursor = Snapshot(context);
	const Sci_Position line = styler.GetLine(start);
	const bool startsAttribute = (styler.GetLineState(line) & 1) != 0;
	notex_spice_lex(&context, &styler, &cursor, words, line, startsAttribute);
	context.Complete();
}

const char *const descriptions[] = {"Keywords", "Keywords2", "Keywords3", nullptr};
}

extern const LexerModule lmSpice(SCLEX_SPICE, LexSpice, "spice", nullptr, descriptions);
