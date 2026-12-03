// Lexilla adapter for the Rust SORCUS installation-file lexer.
// Original lexer by Eugen Bitter and Christoph Baumann at SORCUS Computer,
// based on the ASM lexer by The Black Horus. See ../../lexilla/License.txt.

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

struct SorcusCursor {
	int state;
	int previous;
	int current;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
SorcusCursor Snapshot(const StyleContext &context)
{
	return {context.state, context.chPrev, context.ch, context.atLineStart,
		context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_sorcus_lex(StyleContext *context, SorcusCursor *cursor, WordList *const *words);

void notex_sorcus_advance(StyleContext *context, SorcusCursor *cursor, int style)
{
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_sorcus_state(StyleContext *context, int style, bool paint)
{
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_sorcus_word(StyleContext *context, WordList *const *words)
{
	char word[100]{};
	context->GetCurrent(word, sizeof(word));
	const int styles[] = {SCE_SORCUS_COMMAND, SCE_SORCUS_PARAMETER, SCE_SORCUS_CONSTANT};
	for (unsigned slot = 0; slot < 3; ++slot) {
		if (words[slot]->InList(word))
			return styles[slot];
	}
	return SCE_SORCUS_IDENTIFIER;
}
}

namespace {
void LexSorcus(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler)
{
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	if (style == SCE_SORCUS_STRINGEOL)
		style = SCE_SORCUS_DEFAULT;
	StyleContext context(start, length, style, styler);
	SorcusCursor cursor = Snapshot(context);
	notex_sorcus_lex(&context, &cursor, words);
	context.Complete();
}

const char *const wordLists[] = {"Command", "Parameter", "Constant", nullptr};
}

extern const LexerModule lmSorc(SCLEX_SORCUS, LexSorcus, "sorcins", nullptr, wordLists);
