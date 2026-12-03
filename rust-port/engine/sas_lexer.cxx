// Lexilla adapter for SAS. See ../../lexilla/License.txt.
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

struct SasCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	bool lineStart;
};

namespace {
SasCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.atLineStart};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_sas_lex(StyleContext *context, SasCursor *cursor, WordList *const *words);
void notex_sas_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool foldCompact, bool foldAtElse);

void notex_sas_advance(StyleContext *context, SasCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_sas_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_sas_word(StyleContext *context, WordList *const *words, int state) {
	char buffer[1000];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	if (state == SCE_SAS_MACRO) {
		if (words[0]->InList(buffer))
			return SCE_SAS_MACRO_KEYWORD;
		if (words[1]->InList(buffer))
			return SCE_SAS_BLOCK_KEYWORD;
		if (words[2]->InList(buffer))
			return SCE_SAS_MACRO_FUNCTION;
	} else {
		if (words[3]->InList(buffer))
			return SCE_SAS_STATEMENT;
		if (words[1]->InList(buffer))
			return SCE_SAS_BLOCK_KEYWORD;
	}
	return state;
}

unsigned char notex_sas_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_sas_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_sas_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_sas_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_sas_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexSas(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	SasCursor cursor = Snapshot(context);
	notex_sas_lex(&context, &cursor, words);
	context.Complete();
}

void FoldSas(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_sas_fold(&accessor, first, first + length,
		accessor.GetPropertyInt("fold.compact", 1) != 0,
		accessor.GetPropertyInt("fold.at.else") != 0);
}

constexpr const char *descriptions[] = {
	"Language Keywords", "Macro Keywords", "Types", nullptr,
};
}

extern const LexerModule lmSAS(SCLEX_SAS, LexSas, "sas", FoldSas, descriptions);
