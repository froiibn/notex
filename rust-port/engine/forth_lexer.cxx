// Adapts Lexilla's document and StyleContext ABIs to the Rust Forth lexer.
// Copyright 1998-2003 by Neil Hodgson. See ../../lexilla/License.txt.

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

struct ForthCursor {
	int state;
	int previous;
	int current;
	int next;
	int flags;
};

namespace {

ForthCursor Cursor(const StyleContext &context) {
	return {context.state, context.chPrev, context.ch, context.chNext,
		(context.atLineStart ? 1 : 0) | (context.MatchLineEnd() ? 2 : 0) | (context.More() ? 4 : 0)};
}

}

extern "C" {
void notex_forth_lex(StyleContext *context, ForthCursor *cursor, WordList *const *words);

void notex_forth_forward(StyleContext *context, ForthCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Cursor(*context);
}

void notex_forth_state(StyleContext *context, int style, int paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

unsigned notex_forth_words(StyleContext *context, WordList *const *words) {
	char word[100];
	context->GetCurrentLowered(word, sizeof(word));
	unsigned matches = 0;
	for (unsigned slot = 0; slot < 6; ++slot) {
		if (words[slot]->InList(word))
			matches |= 1u << slot;
	}
	return matches;
}
}

namespace {

void LexForth(Sci_PositionU start, Sci_Position length, int style, WordList *keywords[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start) {
		StyleContext context(start, length, style, styler);
		ForthCursor cursor = Cursor(context);
		notex_forth_lex(&context, &cursor, keywords);
		context.Complete();
	}
}

void FoldForth(Sci_PositionU, Sci_Position, int, WordList *[], Accessor &) {}

const char *const wordLists[] = {
	"control keywords", "keywords", "definition words", "prewords with one argument",
	"prewords with two arguments", "string definition keywords", nullptr,
};

}

extern const LexerModule lmForth(SCLEX_FORTH, LexForth, "forth", FoldForth, wordLists);
