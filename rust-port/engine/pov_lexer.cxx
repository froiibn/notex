// Lexilla adapter for POV-Ray SDL. See ../../lexilla/License.txt.
// Original author Philippe Lhoste. Copyright 1998–2005 Neil Hodgson.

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

struct PovCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
PovCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_pov_lex(StyleContext *context, Accessor *accessor, PovCursor *cursor, WordList *const *words, int depth);
void notex_pov_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int initialStyle, bool foldComment, bool foldDirective, bool foldCompact);

void notex_pov_advance(StyleContext *context, PovCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_pov_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_pov_word(StyleContext *context, WordList *const *words, int state) {
	char buffer[100]{};
	context->GetCurrent(buffer, sizeof(buffer));
	if (state == SCE_POV_DIRECTIVE) {
		const char *word = buffer + 1;
		while (*word == ' ' || *word == '\t')
			++word;
		return words[0]->InList(word) ? SCE_POV_DIRECTIVE : SCE_POV_BADDIRECTIVE;
	}
	for (int index = 1; index < 8; ++index) {
		if (words[index]->InList(buffer))
			return SCE_POV_WORD2 + index - 1;
	}
	return SCE_POV_IDENTIFIER;
}

void notex_pov_set_line_state(StyleContext *context, Accessor *accessor, int depth) {
	accessor->SetLineState(accessor->GetLine(context->currentPos), depth);
}

unsigned char notex_pov_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_pov_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_pov_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_pov_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_pov_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexPov(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const int depth = style == SCE_POV_COMMENT
		? accessor.GetLineState(accessor.GetLine(start) - 1) : 0;
	StyleContext context(start, length, style == SCE_POV_COMMENTLINE || style == SCE_POV_STRINGEOL ? SCE_POV_DEFAULT : style, accessor);
	PovCursor cursor = Snapshot(context);
	notex_pov_lex(&context, &accessor, &cursor, words, depth);
	context.Complete();
}

void FoldPov(Sci_PositionU start, Sci_Position length, int initialStyle, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_pov_fold(&accessor, first, first + length, initialStyle,
		accessor.GetPropertyInt("fold.comment") != 0,
		accessor.GetPropertyInt("fold.directive") != 0,
		accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {
	"Language directives", "Objects & CSG & Appearance", "Types & Modifiers & Items", "Predefined Identifiers",
	"Predefined Functions", "User defined 1", "User defined 2", "User defined 3", nullptr,
};
}

extern const LexerModule lmPOV(SCLEX_POV, LexPov, "pov", FoldPov, descriptions);
