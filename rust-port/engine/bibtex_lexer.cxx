// Lexilla adapter for Bibtex. See ../../lexilla/License.txt.
// Copyright 2008–2010 Sergiu Dotenco.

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

struct BibtexCursor {
	int previous;
	int current;
	int state;
	Sci_Position position;
	bool lineEnd;
	bool more;
};

namespace {
BibtexCursor Snapshot(const StyleContext &context) {
	return {context.chPrev, context.ch, context.state, static_cast<Sci_Position>(context.currentPos),
		context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
Sci_Position notex_bibtex_start(Accessor *accessor, Sci_Position start);
void notex_bibtex_lex(StyleContext *context, BibtexCursor *cursor, Accessor *accessor,
	WordList *words, Sci_Position line, int level, bool compact);

void notex_bibtex_advance(StyleContext *context, BibtexCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_bibtex_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

void notex_bibtex_complete(StyleContext *context) {
	context->Complete();
}

bool notex_bibtex_keyword(WordList *words, const unsigned char *word) {
	return words->InList(reinterpret_cast<const char *>(word));
}

unsigned char notex_bibtex_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_bibtex_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_bibtex_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_bibtex_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexBibtex(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = notex_bibtex_start(&accessor, static_cast<Sci_Position>(start));
	const auto end = static_cast<Sci_Position>(start) + length;
	accessor.StartAt(first);
	accessor.StartSegment(first);
	const auto line = accessor.GetLine(first);
	const int level = accessor.LevelAt(line) & SC_FOLDLEVELNUMBERMASK;
	StyleContext context(first, end - first, SCE_BIBTEX_DEFAULT, accessor);
	BibtexCursor cursor = Snapshot(context);
	notex_bibtex_lex(&context, &cursor, &accessor, words[0], line, level,
		accessor.GetPropertyInt("fold.compact", 1) != 0);
}

const char *const descriptions[] = {"Entry Names", nullptr};
}

extern const LexerModule lmBibTeX(SCLEX_BIBTEX, LexBibtex, "bib", nullptr, descriptions);
