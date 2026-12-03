// Lexilla adapter for DMAP. See ../../lexilla/License.txt.
// Original author Mark Robinson. Copyright 1998–2001 Neil Hodgson.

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

struct DmapCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
	Sci_Position position;
};

namespace {
DmapCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart, static_cast<Sci_Position>(context.currentPos)};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_dmap_lex(StyleContext *context, DmapCursor *cursor, WordList *const *words);
Sci_Position notex_dmap_lex_start(Accessor *accessor, Sci_Position start);
void notex_dmap_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int initialStyle, bool compact);

void notex_dmap_advance(StyleContext *context, DmapCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_dmap_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_dmap_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	for (int index = 0; index < 3; ++index) {
		if (words[index]->InList(buffer))
			return SCE_DMAP_WORD + index;
	}
	return SCE_DMAP_IDENTIFIER;
}

unsigned char notex_dmap_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_dmap_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_dmap_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_dmap_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_dmap_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_dmap_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexDmap(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto origin = notex_dmap_lex_start(&accessor, static_cast<Sci_Position>(start));
	const auto end = static_cast<Sci_Position>(start) + length;
	StyleContext context(origin, end - origin, accessor.StyleAt(origin - 1), accessor);
	DmapCursor cursor = Snapshot(context);
	notex_dmap_lex(&context, &cursor, words);
	context.Complete();
}

void FoldDmap(Sci_PositionU start, Sci_Position length, int initialStyle, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_dmap_fold(&accessor, first, first + length, initialStyle, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {
	"Primary keywords and identifiers", "Intrinsic functions", "Extended and user defined functions", nullptr,
};
}

extern const LexerModule lmDMAP(SCLEX_DMAP, LexDmap, "DMAP", FoldDmap, descriptions);
