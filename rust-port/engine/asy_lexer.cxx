// Lexilla adapter for Asymptote. See ../../lexilla/License.txt.
// Original author instanton.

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

struct AsyCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
AsyCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_asy_lex(StyleContext *context, AsyCursor *cursor, WordList *const *words);
void notex_asy_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int initialStyle, bool foldComment, bool foldCompact, bool foldAtElse);

void notex_asy_advance(StyleContext *context, AsyCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_asy_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_asy_word(StyleContext *context, WordList *const *words) {
	char buffer[1000];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	if (words[0]->InList(buffer))
		return SCE_ASY_WORD;
	if (words[1]->InList(buffer))
		return SCE_ASY_WORD2;
	return SCE_ASY_IDENTIFIER;
}

unsigned char notex_asy_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_asy_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_asy_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

Sci_Position notex_asy_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_asy_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_asy_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexAsy(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	AsyCursor cursor = Snapshot(context);
	notex_asy_lex(&context, &cursor, words);
	context.Complete();
}

void FoldAsy(Sci_PositionU start, Sci_Position length, int initialStyle, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_asy_fold(&accessor, first, first + length, initialStyle,
		accessor.GetPropertyInt("fold.comment") != 0,
		accessor.GetPropertyInt("fold.compact", 1) != 0,
		accessor.GetPropertyInt("fold.at.else") != 0);
}

constexpr const char *descriptions[] = {
	"Primary keywords and identifiers", "Secondary keywords and identifiers", nullptr,
};
}

extern const LexerModule lmASY(SCLEX_ASYMPTOTE, LexAsy, "asy", FoldAsy, descriptions);
