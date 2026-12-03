// Lexilla adapter for REBOL. See ../../lexilla/License.txt.
// Copyright 2005 Pascal Hurni.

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

struct RebolCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
RebolCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_rebol_lex(StyleContext *, Accessor *, RebolCursor *, WordList *const *, int, int, bool);
void notex_rebol_fold(Accessor *, Sci_Position, Sci_Position);

void notex_rebol_advance(StyleContext *context, RebolCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_rebol_state(StyleContext *context, RebolCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_rebol_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrentLowered(reinterpret_cast<char *>(buffer), length);
}

bool notex_rebol_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

unsigned char notex_rebol_relative(StyleContext *context, Sci_Position offset) {
	return static_cast<unsigned char>(context->GetRelative(offset));
}

void notex_rebol_set_state(StyleContext *context, Accessor *accessor, int state) {
	accessor->SetLineState(accessor->GetLine(context->currentPos), state);
}

int notex_rebol_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

unsigned char notex_rebol_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_rebol_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_rebol_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_rebol_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexRebol(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const int nesting = initial == SCE_REBOL_BRACEDSTRING || initial == SCE_REBOL_COMMENTBLOCK
		? accessor.GetLineState(accessor.GetLine(start) - 1) : 0;
	const int style = initial == SCE_REBOL_COMMENTLINE ? SCE_REBOL_DEFAULT : initial;
	StyleContext context(start, length, style, accessor);
	auto cursor = Snapshot(context);
	notex_rebol_lex(&context, &accessor, &cursor, words, initial, nesting, start == 0);
	context.Complete();
}

void FoldRebol(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_rebol_fold(&accessor, first, first + length);
}

constexpr const char *descriptions[] = {"Keywords", nullptr};
}

extern const LexerModule lmREBOL(SCLEX_REBOL, LexRebol, "rebol", FoldRebol, descriptions);
