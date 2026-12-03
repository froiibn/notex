// Lexilla adapter for Tcl/Tk. See ../../lexilla/License.txt.
// Copyright 1998–2001 Andre Arpin.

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

struct TclCursor {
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
TclCursor Snapshot(const StyleContext &context) {
	return {static_cast<Sci_Position>(context.currentPos), context.ch, context.chPrev, context.chNext, context.state, context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_tcl_lex(StyleContext *, Accessor *, TclCursor *, WordList *const *, Sci_Position, bool, bool);

void notex_tcl_advance(StyleContext *context, TclCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_tcl_state(StyleContext *context, TclCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_tcl_token(StyleContext *context, unsigned char *buffer, size_t length) {
	context->GetCurrent(reinterpret_cast<char *>(buffer), length);
}

bool notex_tcl_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

unsigned char notex_tcl_relative(StyleContext *context, Sci_Position offset) {
	return static_cast<unsigned char>(context->GetRelative(offset));
}

Sci_Position notex_tcl_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_tcl_line_state(Accessor *accessor, Sci_Position line) {
	return accessor->GetLineState(line);
}

void notex_tcl_set_line_state(Accessor *accessor, Sci_Position line, int state) {
	accessor->SetLineState(line, state);
}

int notex_tcl_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_tcl_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexTcl(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	auto line = accessor.GetLine(start);
	if (line > 0)
		--line;
	const auto position = accessor.LineStart(line);
	const auto end = static_cast<Sci_Position>(start) + length;
	if (position < 0 || position > end)
		return;
	StyleContext context(position, end - position, SCE_TCL_DEFAULT, accessor);
	auto cursor = Snapshot(context);
	notex_tcl_lex(&context, &accessor, &cursor, words, line,
		accessor.GetPropertyInt("fold.comment") != 0, accessor.GetPropertyInt("fold.compact", 1) != 0);
	context.Complete();
}

constexpr const char *descriptions[] = {"TCL Keywords", "TK Keywords", "iTCL Keywords", "tkCommands",
	"expand", "user1", "user2", "user3", "user4", nullptr};
}

extern const LexerModule lmTCL(SCLEX_TCL, LexTcl, "tcl", nullptr, descriptions);
