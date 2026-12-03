// Lexilla adapter for the Rust plain and indentation lexers.
// Original Null lexer Copyright 1998-2001 by Neil Hodgson.
// See ../../lexilla/License.txt for license terms.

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
void notex_plain_lex(Accessor *document, Sci_PositionU start, Sci_PositionU length);
void notex_indent_fold(Accessor *document, Sci_PositionU start, Sci_PositionU length);

void notex_plain_end(Accessor *document, Sci_PositionU position) {
	document->StartAt(position);
	document->StartSegment(position);
	document->ColourTo(position, 0);
}

Sci_Position notex_indent_line(Accessor *document, Sci_PositionU position) {
	return document->GetLine(position);
}

Sci_PositionU notex_indent_start(Accessor *document, Sci_Position line) {
	return document->LineStart(line);
}

unsigned char notex_indent_byte(Accessor *document, Sci_PositionU position) {
	return document->SafeGetCharAt(position, '\0');
}

void notex_indent_level(Accessor *document, Sci_Position line, int level) {
	document->SetLevel(line, level);
}
}

namespace {
bool ValidRange(Accessor &document, Sci_PositionU start, Sci_Position length) {
	const auto size = static_cast<Sci_PositionU>(document.Length());
	return start <= size && length > 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexPlain(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &document) {
	if (ValidRange(document, start, length))
		notex_plain_lex(&document, start, length);
}

void FoldIndent(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &document) {
	if (ValidRange(document, start, length))
		notex_indent_fold(&document, start, length);
}
}

extern const LexerModule lmNull(SCLEX_NULL, LexPlain, "null");
extern const LexerModule lmIndent(SCLEX_INDENT, LexPlain, "indent", FoldIndent);
