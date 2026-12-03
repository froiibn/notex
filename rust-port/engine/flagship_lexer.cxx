// Scintilla source code edit control
/** @file LexFlagship.cxx
 ** Lexer for Harbour and FlagShip.
 ** (Syntactically compatible to other xBase dialects, like Clipper, dBase, Clip, FoxPro etc.)
 **/
// Copyright 2005 by Randy Butler
// Copyright 2010 by Xavi <jarabal/at/gmail.com> (Harbour)
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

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

struct FlagshipCursor {
	Sci_Position position;
	int current;
	int previous;
	int next;
	int state;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
FlagshipCursor Snapshot(const StyleContext &context) {
	return {static_cast<Sci_Position>(context.currentPos), context.ch, context.chPrev, context.chNext, context.state, context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_flagship_lex(StyleContext *, FlagshipCursor *, WordList *const *, Sci_Position, bool);
void notex_flagship_fold(Accessor *, Sci_Position, Sci_Position);

void notex_flagship_advance(StyleContext *context, FlagshipCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_flagship_state(StyleContext *context, FlagshipCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_flagship_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrentLowered(reinterpret_cast<char *>(buffer), length);
}

bool notex_flagship_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

bool notex_flagship_matches(StyleContext *context, const unsigned char *token) {
	return context->MatchIgnoreCase(reinterpret_cast<const char *>(token));
}

unsigned char notex_flagship_relative(StyleContext *context, Sci_Position offset) {
	return static_cast<unsigned char>(context->GetRelative(offset));
}

Sci_Position notex_flagship_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

unsigned char notex_flagship_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_flagship_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_flagship_indent(Accessor *accessor, Sci_Position line) {
	int flags = 0;
	return accessor->IndentAmount(line, &flags);
}

void notex_flagship_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexFlagship(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, initial, accessor);
	auto cursor = Snapshot(context);
	notex_flagship_lex(&context, &cursor, words, static_cast<Sci_Position>(start) + length,
		accessor.GetPropertyInt("lexer.flagship.styling.within.preprocessor", 1) != 0);
	context.Complete();
}

void FoldFlagship(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_flagship_fold(&accessor, first, first + length);
}

constexpr const char *descriptions[] = {"Keywords Commands", "Std Library Functions", "Procedure, return, exit",
	"Class (oop)", "Doxygen keywords", nullptr};
}

extern const LexerModule lmFlagShip(SCLEX_FLAGSHIP, LexFlagship, "flagship", FoldFlagship, descriptions);
