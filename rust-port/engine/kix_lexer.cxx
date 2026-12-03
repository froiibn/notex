// Lexilla adapter for the Rust KiXtart lexer. See ../../lexilla/License.txt.
// Original lexer Copyright 2004 by Manfred Becker.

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

struct KixCursor {
	int state;
	int previous;
	int current;
	int next;
	int flags;
};

namespace {
KixCursor Snapshot(const StyleContext &context) {
	return {context.state, context.chPrev, context.ch, context.chNext,
		(context.atLineEnd ? 1 : 0) | (context.More() ? 2 : 0)};
}
}

extern "C" {
void notex_kix_lex(StyleContext *context, KixCursor *cursor, WordList *const *words);

void notex_kix_forward(StyleContext *context, KixCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_kix_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

unsigned notex_kix_words(StyleContext *context, WordList *const *words, bool macro) {
	char word[100]{};
	context->GetCurrentLowered(word, sizeof(word));
	if (macro)
		return words[2]->InList(word + 1) ? 4 : 0;
	return (words[0]->InList(word) ? 1 : 0) | (words[1]->InList(word) ? 2 : 0);
}
}

namespace {
void LexKix(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	styler.StartAt(start);
	StyleContext context(start, length, style, styler);
	KixCursor cursor = Snapshot(context);
	notex_kix_lex(&context, &cursor, words);
	context.Complete();
}
}

extern const LexerModule lmKix(SCLEX_KIX, LexKix, "kix");
