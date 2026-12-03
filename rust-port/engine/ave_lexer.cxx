// Lexilla adapter for Ave. See ../../lexilla/License.txt.
// Original author Alexey Yutkin. Copyright 1998–2002 Neil Hodgson.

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

struct AveCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
AveCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_ave_lex(StyleContext *context, Accessor *accessor, AveCursor *cursor, WordList *const *words);
void notex_ave_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact);

void notex_ave_advance(StyleContext *context, AveCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_ave_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

void notex_ave_reset_line(StyleContext *context, Accessor *accessor) {
	accessor->SetLineState(accessor->GetLine(context->currentPos), 0);
}

int notex_ave_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	constexpr int styles[] = {SCE_AVE_WORD, SCE_AVE_WORD2, SCE_AVE_WORD3,
		SCE_AVE_WORD4, SCE_AVE_WORD5, SCE_AVE_WORD6};
	for (int index = 0; index < 6; ++index) {
		if (words[index]->InList(buffer))
			return styles[index];
	}
	return SCE_AVE_IDENTIFIER;
}

unsigned char notex_ave_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_ave_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_ave_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_ave_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_ave_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexAve(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style == SCE_AVE_STRINGEOL ? SCE_AVE_DEFAULT : style, accessor);
	AveCursor cursor = Snapshot(context);
	notex_ave_lex(&context, &accessor, &cursor, words);
	context.Complete();
}

void FoldAve(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_ave_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

}

extern const LexerModule lmAVE(SCLEX_AVE, LexAve, "ave", FoldAve);
