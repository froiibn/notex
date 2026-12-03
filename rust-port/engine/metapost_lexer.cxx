// Lexilla adapter for MetaPost by Hans Hagen. See ../../lexilla/License.txt.
// Copyright 1998–2003 Neil Hodgson.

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

struct MetapostCursor {
	int current;
	int next;
	int state;
	Sci_Position length;
	bool lineEnd;
	bool more;
};

namespace {
MetapostCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.LengthCurrent(), context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_metapost_lex(StyleContext *, Accessor *, MetapostCursor *, WordList *const *, Sci_Position, bool, int);
void notex_metapost_fold(Accessor *, WordList *const *, Sci_Position, Sci_Position, bool);

void notex_metapost_advance(StyleContext *context, MetapostCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_metapost_state(StyleContext *context, MetapostCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_metapost_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrent(reinterpret_cast<char *>(buffer), length);
}

bool notex_metapost_word(WordList *const *words, int index, const unsigned char *token) {
	return index >= 0 && index <= KEYWORDSET_MAX && words[index]->InList(reinterpret_cast<const char *>(token));
}

unsigned char notex_metapost_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_metapost_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_metapost_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_metapost_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexMetapost(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, SCE_METAPOST_TEXT, accessor);
	auto cursor = Snapshot(context);
	notex_metapost_lex(&context, &accessor, &cursor, words, static_cast<Sci_Position>(start) + length,
		accessor.GetPropertyInt("lexer.metapost.comment.process", 0) == 1,
		accessor.GetPropertyInt("lexer.metapost.interface.default", 1));
	context.Complete();
}

void FoldMetapost(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_metapost_fold(&accessor, words, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {"MetaPost", "MetaFun", nullptr};
}

extern const LexerModule lmMETAPOST(SCLEX_METAPOST, LexMetapost, "metapost", FoldMetapost, descriptions);
