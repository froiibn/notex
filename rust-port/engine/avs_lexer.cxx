// Lexilla adapter for AviSynth. See ../../lexilla/License.txt.
// Copyright 2012 Bruno Barbieri.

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

struct AvsCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
AvsCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_avs_lex(StyleContext *context, Accessor *accessor, AvsCursor *cursor, WordList *const *words, int depth);
void notex_avs_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int initialStyle, bool foldComment, bool foldCompact);

void notex_avs_advance(StyleContext *context, AvsCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_avs_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_avs_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	for (int index = 0; index < 6; ++index) {
		if (words[index]->InList(buffer))
			return SCE_AVS_KEYWORD + index;
	}
	return SCE_AVS_IDENTIFIER;
}

bool notex_avs_match_triple(StyleContext *context) {
	return context->Match("\"\"\"");
}

void notex_avs_set_line_state(StyleContext *context, Accessor *accessor, int depth) {
	accessor->SetLineState(accessor->GetLine(context->currentPos), depth);
}

unsigned char notex_avs_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_avs_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_avs_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_avs_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_avs_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexAvs(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const int depth = style == SCE_AVS_COMMENTBLOCK || style == SCE_AVS_COMMENTBLOCKN
		? accessor.GetLineState(accessor.GetLine(start) - 1) : 0;
	StyleContext context(start, length, style == SCE_AVS_COMMENTLINE ? SCE_AVS_DEFAULT : style, accessor);
	AvsCursor cursor = Snapshot(context);
	notex_avs_lex(&context, &accessor, &cursor, words, depth);
	context.Complete();
}

void FoldAvs(Sci_PositionU start, Sci_Position length, int initialStyle, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_avs_fold(&accessor, first, first + length, initialStyle,
		accessor.GetPropertyInt("fold.comment") != 0, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {
	"Keywords", "Filters", "Plugins", "Functions", "Clip properties", "User defined functions", nullptr,
};
}

extern const LexerModule lmAVS(SCLEX_AVS, LexAvs, "avs", FoldAvs, descriptions);
