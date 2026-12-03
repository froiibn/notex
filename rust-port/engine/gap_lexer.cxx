// Lexilla adapter for GAP. See ../../lexilla/License.txt.
// Original copyright 2007 Istvan Szollosi.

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

struct GapCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
GapCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_gap_lex(StyleContext *context, GapCursor *cursor, WordList *const *words);
void notex_gap_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int initialStyle);

void notex_gap_advance(StyleContext *context, GapCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_gap_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_gap_word(StyleContext *context, WordList *const *words) {
	char buffer[1000];
	context->GetCurrent(buffer, sizeof(buffer));
	for (int index = 0; index < 4; ++index) {
		if (words[index]->InList(buffer))
			return SCE_GAP_KEYWORD + index;
	}
	return SCE_GAP_IDENTIFIER;
}

unsigned char notex_gap_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_gap_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_gap_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_gap_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_gap_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexGap(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style == SCE_GAP_STRINGEOL ? SCE_GAP_DEFAULT : style, accessor);
	GapCursor cursor = Snapshot(context);
	notex_gap_lex(&context, &cursor, words);
	context.Complete();
}

void FoldGap(Sci_PositionU start, Sci_Position length, int initialStyle, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_gap_fold(&accessor, first, first + length, initialStyle);
}

constexpr const char *descriptions[] = {
	"Keywords 1", "Keywords 2", "Keywords 3 (unused)", "Keywords 4 (unused)", nullptr,
};
}

extern const LexerModule lmGAP(SCLEX_GAP, LexGap, "gap", FoldGap, descriptions);
