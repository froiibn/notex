// Lexilla adapter for PostScript by Nigel Hathaway. See ../../lexilla/License.txt.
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

struct PsCursor {
	Sci_Position position;
	int current;
	int previous;
	int next;
	int state;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
PsCursor Snapshot(const StyleContext &context) {
	return {static_cast<Sci_Position>(context.currentPos), context.ch, context.chPrev, context.chNext,
		context.state, context.atLineStart, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_ps_lex(StyleContext *, PsCursor *, Accessor *, WordList *const *, int);
void notex_ps_fold(Accessor *, Sci_Position, Sci_Position, bool, bool);

void notex_ps_advance(StyleContext *context, PsCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_ps_state(StyleContext *context, PsCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_ps_token(StyleContext *context, unsigned char *buffer, size_t size) {
	context->GetCurrent(reinterpret_cast<char *>(buffer), size);
}

bool notex_ps_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

int notex_ps_relative(StyleContext *context, Sci_Position offset) {
	return context->GetRelative(offset);
}

void notex_ps_colour(Accessor *accessor, Sci_Position position, int style) {
	accessor->ColourTo(position, style);
}

unsigned char notex_ps_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_ps_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_ps_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_ps_line_state(Accessor *accessor, Sci_Position line) {
	return accessor->GetLineState(line);
}

void notex_ps_set_line_state(Accessor *accessor, Sci_Position line, int state) {
	accessor->SetLineState(line, state);
}

int notex_ps_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_ps_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexPs(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, initial, accessor);
	auto cursor = Snapshot(context);
	notex_ps_lex(&context, &cursor, &accessor, words, accessor.GetPropertyInt("ps.level", 3));
	context.Complete();
}

void FoldPs(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor) || !length)
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_ps_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0,
		accessor.GetPropertyInt("fold.at.else", 0) != 0);
}

constexpr const char *descriptions[] = {
	"PS Level 1 operators", "PS Level 2 operators", "PS Level 3 operators",
	"RIP-specific operators", "User-defined operators", nullptr,
};
}

extern const LexerModule lmPS(SCLEX_PS, LexPs, "ps", FoldPs, descriptions);

