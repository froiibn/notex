// Lexilla adapter for Lout. See ../../lexilla/License.txt.
// Original copyright 2003 by Kein-Hong Man.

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

struct LoutCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
LoutCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_lout_lex(StyleContext *context, LoutCursor *cursor, WordList *const *words);
void notex_lout_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact);

void notex_lout_advance(StyleContext *context, LoutCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_lout_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

bool notex_lout_keyword(StyleContext *context, WordList *const *words, size_t slot) {
	char buffer[100];
	context->GetCurrent(buffer, sizeof(buffer));
	return words[slot]->InList(buffer);
}

unsigned char notex_lout_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_lout_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_lout_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_lout_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_lout_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexLout(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	LoutCursor cursor = Snapshot(context);
	notex_lout_lex(&context, &cursor, words);
	context.Complete();
}

void FoldLout(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_lout_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

const char *const descriptions[] = {
	"Predefined identifiers", "Predefined delimiters", "Predefined keywords", nullptr
};
}

extern const LexerModule lmLout(SCLEX_LOUT, LexLout, "lout", FoldLout, descriptions);
