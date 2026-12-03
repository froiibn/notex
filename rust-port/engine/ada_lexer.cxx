// Lexilla adapter for Ada 95. See ../../lexilla/License.txt.
// Copyright 2002 Sergey Koshcheyev.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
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

struct AdaCursor {
	int current;
	int previous;
	int next;
	bool lineEnd;
	bool more;
};

namespace {
AdaCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chPrev, context.chNext, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_ada_lex(StyleContext *, Accessor *, AdaCursor *, WordList *, Sci_Position, bool);

void notex_ada_advance(StyleContext *context, AdaCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_ada_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

bool notex_ada_word(WordList *words, const unsigned char *token) {
	return words->InList(reinterpret_cast<const char *>(token));
}

void notex_ada_set_line_state(Accessor *accessor, Sci_Position line, bool attribute) {
	accessor->SetLineState(line, attribute);
}
}

namespace {
void LexAda(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	StyleContext context(start, length, initial, accessor);
	auto cursor = Snapshot(context);
	const auto line = accessor.GetLine(start);
	notex_ada_lex(&context, &accessor, &cursor, words[0], line, (accessor.GetLineState(line) & 1) != 0);
	context.Complete();
}

constexpr const char *descriptions[] = {"Keywords", nullptr};
}

extern const LexerModule lmAda(SCLEX_ADA, LexAda, "ada", nullptr, descriptions);
