// Lexilla adapter for Eiffel. See ../../lexilla/License.txt.
// Copyright 1998–2001 Neil Hodgson.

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

struct EiffelCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
EiffelCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_eiffel_lex(StyleContext *context, EiffelCursor *cursor, WordList *const *words);
void notex_eiffel_fold_indent(Accessor *accessor, Sci_Position start, Sci_Position end);
void notex_eiffel_fold_keywords(Accessor *accessor, Sci_Position start, Sci_Position end);

void notex_eiffel_advance(StyleContext *context, EiffelCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_eiffel_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

bool notex_eiffel_keyword(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	return words[0]->InList(buffer);
}

unsigned char notex_eiffel_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_eiffel_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_eiffel_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_eiffel_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_eiffel_indent(Accessor *accessor, Sci_Position line) {
	int flags = 0;
	return accessor->IndentAmount(line, &flags, [](Accessor &document, Sci_Position position, Sci_Position length) {
		return length > 1 && document[position] == '-' && document[position + 1] == '-';
	});
}

int notex_eiffel_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_eiffel_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexEiffel(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	EiffelCursor cursor = Snapshot(context);
	notex_eiffel_lex(&context, &cursor, words);
	context.Complete();
}

void FoldEiffelIndent(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_eiffel_fold_indent(&accessor, first, first + length);
}

void FoldEiffelKeywords(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_eiffel_fold_keywords(&accessor, first, first + length);
}

const char *const descriptions[] = {"Keywords", nullptr};
}

extern const LexerModule lmEiffel(SCLEX_EIFFEL, LexEiffel, "eiffel", FoldEiffelIndent, descriptions);
extern const LexerModule lmEiffelkw(SCLEX_EIFFELKW, LexEiffel, "eiffelkw", FoldEiffelKeywords, descriptions);
