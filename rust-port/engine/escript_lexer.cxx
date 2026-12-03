// Lexilla adapter for EScript. See ../../lexilla/License.txt.
// Original copyright 2003 by Patrizio Bekerle.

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

struct EScriptCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
EScriptCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_escript_lex(StyleContext *context, EScriptCursor *cursor, WordList *const *words, bool caseSensitive);
void notex_escript_fold(Accessor *accessor, Sci_Position start, Sci_Position end, int style, bool compact);

void notex_escript_advance(StyleContext *context, EScriptCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_escript_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_escript_word(StyleContext *context, WordList *const *words, bool caseSensitive) {
	char buffer[100];
	if (caseSensitive)
		context->GetCurrent(buffer, sizeof(buffer));
	else
		context->GetCurrentLowered(buffer, sizeof(buffer));
	constexpr int styles[] = {SCE_ESCRIPT_WORD, SCE_ESCRIPT_WORD2, SCE_ESCRIPT_WORD3};
	for (int index = 0; index < 3; ++index) {
		if (words[index]->InList(buffer))
			return styles[index];
	}
	return SCE_ESCRIPT_IDENTIFIER;
}

unsigned char notex_escript_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_escript_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_escript_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_escript_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_escript_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexEScript(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, style, accessor);
	EScriptCursor cursor = Snapshot(context);
	notex_escript_lex(&context, &cursor, words, accessor.GetPropertyInt("escript.case.sensitive", 0) != 0);
	context.Complete();
}

void FoldEScript(Sci_PositionU start, Sci_Position length, int style, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_escript_fold(&accessor, first, first + length, style, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

const char *const descriptions[] = {
	"Primary keywords and identifiers", "Intrinsic functions", "Extended and user defined functions", nullptr
};
}

extern const LexerModule lmESCRIPT(SCLEX_ESCRIPT, LexEScript, "escript", FoldEScript, descriptions);
