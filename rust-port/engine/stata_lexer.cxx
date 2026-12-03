// Lexilla adapter for Stata. See ../../lexilla/License.txt.
// Original author Luke Rasmussen.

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

struct StataCursor {
	int current;
	int next;
	int state;
	bool lineStart;
	bool more;
};

namespace {
StataCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineStart, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_stata_lex(StyleContext *context, StataCursor *cursor, WordList *const *words);
void notex_stata_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact, bool atElse);

void notex_stata_advance(StyleContext *context, StataCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_stata_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_stata_word(StyleContext *context, WordList *const *words) {
	char buffer[1000];
	context->GetCurrent(buffer, sizeof(buffer));
	if (words[0]->InList(buffer))
		return SCE_STATA_WORD;
	if (words[1]->InList(buffer))
		return SCE_STATA_TYPE;
	return SCE_STATA_IDENTIFIER;
}

unsigned char notex_stata_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_stata_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_stata_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_stata_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_stata_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexStata(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	StataCursor cursor = Snapshot(context);
	notex_stata_lex(&context, &cursor, words);
	context.Complete();
}

void FoldStata(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_stata_fold(&accessor, first, first + length,
		accessor.GetPropertyInt("fold.compact", 1) != 0,
		accessor.GetPropertyInt("fold.at.else") != 0);
}

const char *const descriptions[] = {
	"Language Keywords", "Types", nullptr
};
}

extern const LexerModule lmStata(SCLEX_STATA, LexStata, "stata", FoldStata, descriptions);
