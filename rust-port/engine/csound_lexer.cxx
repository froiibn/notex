// Lexilla adapter for Csound. See ../../lexilla/License.txt.
// Original copyright 1998–2003 by Neil Hodgson, written by Georg Ritter.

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

struct CsoundCursor {
	int character;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

struct CsoundWord {
	int style;
	unsigned char first;
};

namespace {
CsoundCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_csound_lex(StyleContext *context, CsoundCursor *cursor, WordList *const *words);
void notex_csound_fold(Accessor *accessor, Sci_Position start, Sci_Position end);

void notex_csound_advance(StyleContext *context, CsoundCursor *cursor) {
	context->Forward();
	*cursor = Snapshot(*context);
}

void notex_csound_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

CsoundWord notex_csound_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrent(buffer, sizeof(buffer));
	constexpr int styles[] = {SCE_CSOUND_OPCODE, SCE_CSOUND_HEADERSTMT, SCE_CSOUND_USERKEYWORD};
	for (int index = 0; index < 3; ++index) {
		if (words[index]->InList(buffer))
			return {styles[index], 0};
	}
	return {SCE_CSOUND_IDENTIFIER, static_cast<unsigned char>(buffer[0])};
}

unsigned char notex_csound_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_csound_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_csound_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_csound_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_csound_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexCsound(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	if (style == SCE_CSOUND_STRINGEOL)
		style = SCE_CSOUND_DEFAULT;
	StyleContext context(start, length, style, accessor);
	CsoundCursor cursor = Snapshot(context);
	notex_csound_lex(&context, &cursor, words);
	context.Complete();
}

void FoldCsound(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_csound_fold(&accessor, first, first + length);
}

const char *const descriptions[] = {"Opcodes", "Header Statements", "User keywords", nullptr};
}

extern const LexerModule lmCsound(SCLEX_CSOUND, LexCsound, "csound", FoldCsound, descriptions);
