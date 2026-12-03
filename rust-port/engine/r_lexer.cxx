// Adapts Lexilla's document and StyleContext ABIs to the Rust R lexer.
// Copyright 1998-2002 by Neil Hodgson. See ../../lexilla/License.txt.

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

struct RCursor {
	Sci_PositionU position;
	Sci_Position line;
	int current;
	int next;
	int style;
	int flags;
};

namespace {

RCursor Cursor(const StyleContext &context) {
	return {context.currentPos, static_cast<Sci_Position>(context.currentLine), context.ch, context.chNext,
		context.state, (context.atLineStart ? 1 : 0) | (context.atLineEnd ? 2 : 0) |
		(context.More() ? 4 : 0) | (context.MatchLineEnd() ? 8 : 0)};
}

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

}

extern "C" {
void notex_r_lex(StyleContext *context, Accessor *styler, RCursor *cursor, WordList *words[], int escape);
void notex_r_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU end, int compact, int atElse);

void notex_r_forward(StyleContext *context, RCursor *cursor, int count, int style) {
	context->Forward(count);
	if (style >= 0)
		context->SetState(style);
	*cursor = Cursor(*context);
}

void notex_r_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_r_keyword(StyleContext *context, WordList *words[]) {
	char token[100]{};
	context->GetCurrent(token, sizeof(token));
	for (int slot = 0; slot < 3; ++slot) {
		if (words[slot]->InList(token))
			return slot;
	}
	return -1;
}

unsigned char notex_r_byte(Accessor *styler, Sci_PositionU position) {
	return static_cast<unsigned char>(styler->SafeGetCharAt(position));
}

int notex_r_line_state(Accessor *styler, Sci_Position line) {
	return styler->GetLineState(line);
}

void notex_r_set_line_state(Accessor *styler, Sci_Position line, int state) {
	styler->SetLineState(line, state);
}

void notex_r_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                  unsigned char *text, unsigned char *styles) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
	for (Sci_PositionU index = 0; index < count; ++index)
		styles[index] = static_cast<unsigned char>(styler->StyleIndexAt(start + index));
}

Sci_Position notex_r_line(Accessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

int notex_r_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_r_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

void LexR(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		StyleContext context(start, length, style, styler);
		RCursor cursor = Cursor(context);
		notex_r_lex(&context, &styler, &cursor, words, styler.GetPropertyInt("lexer.r.escape.sequence"));
		context.Complete();
	}
}

void FoldR(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_r_fold(&styler, start, start + length,
			styler.GetPropertyInt("fold.compact", 1), styler.GetPropertyInt("fold.at.else"));
}

const char *const wordLists[] = {
	"Language Keywords", "Base / Default package function", "Other Package Functions",
	"Unused", "Unused", nullptr,
};

}

extern const LexerModule lmR(SCLEX_R, LexR, "r", FoldR, wordLists);
