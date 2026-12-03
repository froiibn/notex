// Lexilla adapter for the Rust ASN.1 lexer.
// Original lexer Copyright 2004 by Herr Pfarrer. See ../../lexilla/License.txt.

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

struct Asn1Cursor
{
	int state;
	int previous;
	int current;
	int next;
	bool more;
};

namespace
{
Asn1Cursor Snapshot(const StyleContext &context)
{
	return {context.state, context.chPrev, context.ch, context.chNext, context.More()};
}
}

extern "C" {
void notex_asn1_lex(StyleContext *context, Asn1Cursor *cursor, WordList *const *words);

void notex_asn1_advance(StyleContext *context, Asn1Cursor *cursor, int style)
{
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_asn1_state(StyleContext *context, int style, bool paint)
{
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

unsigned notex_asn1_word(StyleContext *context, WordList *const *words)
{
	char word[100]{};
	context->GetCurrent(word, sizeof(word));
	for (unsigned slot = 0; slot < 4; ++slot)
	{
		if (words[slot]->InList(word))
			return slot;
	}
	return 4;
}
}

namespace
{
void LexAsn1(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler)
{
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	StyleContext context(start, length, style, styler);
	Asn1Cursor cursor = Snapshot(context);
	notex_asn1_lex(&context, &cursor, words);
	context.Complete();
}

void FoldAsn1(Sci_PositionU, Sci_Position, int, WordList *[], Accessor &)
{
	// The original ASN.1 lexer leaves all fold levels unchanged.
}

const char *const wordLists[] = {"Keywords", "Attributes", "Descriptors", "Types", nullptr};
}

extern const LexerModule lmAsn1(SCLEX_ASN1, LexAsn1, "asn1", FoldAsn1, wordLists);
