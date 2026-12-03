// Lexilla adapter for Standard ML and OCaml. See ../../lexilla/License.txt.
// Copyright 2009 James Moffatt and Yuzhou Xin, 2005 Robert Roessler.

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

struct SmlCursor {
	Sci_Position position;
	int current;
	int previous;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
SmlCursor Snapshot(const StyleContext &context) {
	return {static_cast<Sci_Position>(context.currentPos), context.ch, context.chPrev,
		context.chNext, context.state, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_sml_lex(StyleContext *, Accessor *, SmlCursor *, WordList *const *, bool);
void notex_caml_lex(StyleContext *, Accessor *, SmlCursor *, WordList *const *, bool, bool);

void notex_sml_advance(StyleContext *context, SmlCursor *cursor, int current) {
	context->ch = current;
	context->Forward();
	*cursor = Snapshot(*context);
}

void notex_sml_style(StyleContext *context, int style) {
	context->ChangeState(style);
}

void notex_sml_paint(StyleContext *context, Accessor *accessor, Sci_Position end, int next) {
	if (end >= accessor->Length())
		end = accessor->Length() - 1;
	accessor->ColourTo(static_cast<Sci_PositionU>(end), context->state);
	context->ChangeState(next);
}

unsigned char notex_sml_relative(StyleContext *context, Sci_Position offset) {
	return static_cast<unsigned char>(context->GetRelative(offset));
}

int notex_sml_word(WordList *const *words, const unsigned char *token) {
	const auto word = reinterpret_cast<const char *>(token);
	for (int index = 0; index < 3; ++index) {
		if (words[index]->InList(word))
			return SCE_SML_KEYWORD + index;
	}
	return SCE_SML_IDENTIFIER;
}

int notex_caml_white_end(Accessor *accessor, Sci_Position end) {
	const auto paintEnd = end < accessor->Length() ? end : accessor->Length() - 1;
	accessor->ColourTo(static_cast<Sci_PositionU>(paintEnd), SCE_CAML_WHITE);
	accessor->Flush();
	for (Sci_Position position = paintEnd - 2; position >= 0; --position) {
		const int style = accessor->StyleAt(position);
		if (style != SCE_CAML_WHITE)
			return style;
	}
	return SCE_CAML_STRING;
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexSML(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	auto cursor = Snapshot(context);
	notex_sml_lex(&context, &accessor, &cursor, words, accessor.GetPropertyInt("lexer.caml.magic", 0) != 0);
	context.Complete();
}

void LexCaml(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	auto cursor = Snapshot(context);
	notex_caml_lex(&context, &accessor, &cursor, words, accessor.GetPropertyInt("lexer.caml.magic", 0) != 0,
		words[0]->InList("andalso"));
	context.Complete();
}

void Fold(Sci_PositionU, Sci_Position, int, WordList *[], Accessor &) {}

constexpr const char *descriptions[] = {"Keywords", "Keywords2", "Keywords3", nullptr};
}

extern const LexerModule lmSML(SCLEX_SML, LexSML, "SML", Fold, descriptions);
extern const LexerModule lmCaml(SCLEX_CAML, LexCaml, "caml", Fold, descriptions);
