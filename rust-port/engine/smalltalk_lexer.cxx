// Adapts Lexilla's native lexer ABI to the Rust Smalltalk lexer.
// Copyright 1998-2002 by Neil Hodgson. See ../../lexilla/License.txt.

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

struct SmalltalkCursor {
	int current;
	int next;
	int more;
};

namespace {

SmalltalkCursor Cursor(const StyleContext &context) {
	return {context.ch, context.chNext, context.More()};
}

}

extern "C" {
void notex_smalltalk_lex(StyleContext *context, SmalltalkCursor *cursor, WordList *words, int initStyle);

void notex_smalltalk_forward(StyleContext *context, SmalltalkCursor *cursor) {
	context->Forward();
	*cursor = Cursor(*context);
}

void notex_smalltalk_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_smalltalk_relative(StyleContext *context, Sci_Position offset) {
	return context->GetRelative(offset);
}

bool notex_smalltalk_is_selector(const WordList *words, const char *word, Sci_PositionU length) {
	return words->InList(std::string_view(word, length));
}
}

namespace {

void LexSmalltalk(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start) {
		StyleContext context(start, length, style, styler);
		SmalltalkCursor cursor = Cursor(context);
		notex_smalltalk_lex(&context, &cursor, words[0], style);
		context.Complete();
	}
}

const char *const wordLists[] = {"Special selectors", nullptr};

}

extern const LexerModule lmSmalltalk(SCLEX_SMALLTALK, LexSmalltalk, "smalltalk", nullptr, wordLists);
