// Lexilla adapter for Structured Text by Pavel Bulochkin.
// See ../../lexilla/License.txt.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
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

struct SttxtCursor {
	int current;
	int previous;
	int next;
	int state;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
SttxtCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chPrev, context.chNext, context.state, context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_sttxt_lex(StyleContext *, SttxtCursor *, WordList *const *);
void notex_sttxt_fold(Accessor *, Sci_Position, Sci_Position, int, bool, bool, bool);

void notex_sttxt_advance(StyleContext *context, SttxtCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_sttxt_state(StyleContext *context, SttxtCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_sttxt_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrentLowered(reinterpret_cast<char *>(buffer), length);
}

bool notex_sttxt_word(WordList *const *words, size_t index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

Sci_Position notex_sttxt_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_sttxt_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

unsigned char notex_sttxt_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_sttxt_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_sttxt_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_sttxt_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexSttxt(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, initial, accessor);
	auto cursor = Snapshot(context);
	notex_sttxt_lex(&context, &cursor, words);
	context.Complete();
}

void FoldSttxt(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_sttxt_fold(&accessor, first, first + length, initial, accessor.GetPropertyInt("fold.comment") != 0,
		accessor.GetPropertyInt("fold.preprocessor") != 0, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {"Keywords", "Types", "Functions", "FB", "Local_Var", "Local_Pragma", nullptr};
}

extern const LexerModule lmSTTXT(SCLEX_STTXT, LexSttxt, "fcST", FoldSttxt, descriptions);
