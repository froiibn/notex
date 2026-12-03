// Lexilla adapter for Specman E. See ../../lexilla/License.txt.
// Original author Avi Yegudin. Copyright 1998–2002 Neil Hodgson.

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

struct SpecmanCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
SpecmanCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_specman_lex(StyleContext *context, SpecmanCursor *cursor, WordList *const *words);
void notex_specman_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool foldComment, bool foldCompact, bool foldAtElse);

void notex_specman_advance(StyleContext *context, SpecmanCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_specman_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_specman_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrent(buffer, sizeof(buffer));
	constexpr int styles[] = {SCE_SN_WORD, SCE_SN_WORD2, SCE_SN_WORD3, SCE_SN_USER};
	for (int index = 0; index < 4; ++index) {
		if (words[index]->InList(buffer))
			return styles[index];
	}
	return SCE_SN_IDENTIFIER;
}

bool notex_specman_bang(StyleContext *context) {
	return context->Match("//!") || context->Match("--!");
}

unsigned char notex_specman_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_specman_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_specman_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_specman_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_specman_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexSpecman(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style == SCE_SN_STRINGEOL ? SCE_SN_CODE : style, accessor);
	SpecmanCursor cursor = Snapshot(context);
	notex_specman_lex(&context, &cursor, words);
	context.Complete();
}

void FoldSpecman(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_specman_fold(&accessor, first, first + length,
		accessor.GetPropertyInt("fold.comment") != 0,
		accessor.GetPropertyInt("fold.compact", 1) != 0,
		accessor.GetPropertyInt("fold.at.else") != 0);
}

constexpr const char *descriptions[] = {
	"Primary keywords and identifiers", "Secondary keywords and identifiers",
	"Sequence keywords and identifiers", "User defined keywords and identifiers", "Unused", nullptr,
};
}

extern const LexerModule lmSpecman(SCLEX_SPECMAN, LexSpecman, "specman", FoldSpecman, descriptions);
