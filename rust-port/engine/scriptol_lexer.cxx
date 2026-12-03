// Scintilla source code edit control
/** @file LexScriptol.cxx
 ** Lexer for Scriptol.
 **/

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_scriptol_lex(Accessor *, WordList *, Sci_Position, Sci_Position, int);
void notex_scriptol_fold(Accessor *, Sci_Position, Sci_Position, int);
bool notex_scriptol_is_comment(Accessor *, Sci_Position, Sci_Position);

unsigned char notex_scriptol_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_scriptol_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

bool notex_scriptol_word(WordList *words, const unsigned char *token) {
	return words->InList(reinterpret_cast<const char *>(token));
}

void notex_scriptol_start(Accessor *accessor, Sci_Position position) {
	accessor->StartAt(position);
	accessor->StartSegment(position);
}

void notex_scriptol_paint(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(end, style);
}

int notex_scriptol_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_scriptol_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_scriptol_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_scriptol_indent(Accessor *accessor, Sci_Position line) {
	int flags = 0;
	return accessor->IndentAmount(line, &flags, [](Accessor &styler, Sci_Position position, Sci_Position length) {
		return notex_scriptol_is_comment(&styler, position, length);
	});
}

void notex_scriptol_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexScriptol(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_scriptol_lex(&accessor, words[0], first, first + length, initial);
}

void FoldScriptol(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_scriptol_fold(&accessor, first, first + length, initial);
}
}

extern const LexerModule lmScriptol(SCLEX_SCRIPTOL, LexScriptol, "scriptol", FoldScriptol);
