// Lexilla adapter for Gettext PO styling and folding.
// Original lexer Copyright 2012 by Colomban Wendling. See ../../lexilla/License.txt.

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

struct PoCursor
{
	Sci_PositionU position;
	int state;
	int current;
	int next;
	bool atLineStart;
	bool atLineEnd;
	bool more;
};

namespace
{
PoCursor Snapshot(const StyleContext &context)
{
	return {context.currentPos, context.state, context.ch, context.chNext,
		context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_po_lex(StyleContext *context, Accessor *styler, PoCursor *cursor, int initialLineState);
void notex_po_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU length,
	Sci_PositionU documentLength, bool foldCompact, bool foldComments);

void notex_po_advance(StyleContext *context, PoCursor *cursor, int style)
{
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_po_state(StyleContext *context, int style, bool paint)
{
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

bool notex_po_match(StyleContext *context, const char *text)
{
	return context->Match(text);
}

int notex_po_char_at(Accessor *styler, Sci_PositionU position)
{
	return styler->SafeGetCharAt(position);
}

Sci_Position notex_po_line_at(Accessor *styler, Sci_PositionU position)
{
	return styler->GetLine(position);
}

int notex_po_line_state(Accessor *styler, Sci_Position line)
{
	return styler->GetLineState(line);
}

void notex_po_update_line_state(Accessor *styler, Sci_PositionU position, int state)
{
	styler->SetLineState(styler->GetLine(position), state);
}

int notex_po_level(Accessor *styler, Sci_Position line)
{
	return styler->LevelAt(line);
}

void notex_po_set_level(Accessor *styler, Sci_Position line, int level)
{
	styler->SetLevel(line, level);
}
}

namespace
{
bool IsValidRange(Sci_PositionU start, Sci_Position length, Sci_PositionU documentLength)
{
	return start <= documentLength && length >= 0
		&& static_cast<Sci_PositionU>(length) <= documentLength - start;
}

void LexPo(Sci_PositionU start, Sci_Position length, int style, WordList *[], Accessor &styler)
{
	if (!IsValidRange(start, length, styler.Length()))
		return;
	StyleContext context(start, length, style, styler);
	PoCursor cursor = Snapshot(context);
	const Sci_Position line = styler.GetLine(start);
	const int initialLineState = line > 0 ? styler.GetLineState(line - 1) : SCE_PO_DEFAULT;
	notex_po_lex(&context, &styler, &cursor, initialLineState);
	context.Complete();
}

void FoldPo(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler)
{
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (!styler.GetPropertyInt("fold") || !IsValidRange(start, length, size))
		return;
	notex_po_fold(&styler, start, length, size,
		styler.GetPropertyInt("fold.compact") != 0, styler.GetPropertyInt("fold.comment") != 0);
}

const char *const wordLists[] = {nullptr};
}

extern const LexerModule lmPO(SCLEX_PO, LexPo, "po", FoldPo, wordLists);
