// Adapts Lexilla's C++ document ABI to the Rust diff lexer.
// Copyright 1998-2001 by Neil Hodgson. See ../../lexilla/License.txt.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"

using Lexilla::Accessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_diff_lex(Accessor *styler, Sci_PositionU start, Sci_PositionU end);
void notex_diff_fold(Accessor *styler, Sci_Position start, Sci_Position end);

void notex_diff_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
}

void notex_diff_colour_to(Accessor *styler, Sci_PositionU end, int style) {
	styler->ColourTo(end - 1, style);
}

Sci_Position notex_diff_line(Accessor *styler, Sci_Position position) {
	return styler->GetLine(position);
}

Sci_Position notex_diff_line_start(Accessor *styler, Sci_Position line) {
	return styler->LineStart(line);
}

int notex_diff_style(Accessor *styler, Sci_Position position) {
	return styler->StyleAt(position);
}

unsigned char notex_diff_byte(Accessor *styler, Sci_Position position) {
	return static_cast<unsigned char>((*styler)[position]);
}

int notex_diff_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_diff_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexDiff(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		styler.StartAt(start);
		styler.StartSegment(start);
		notex_diff_lex(&styler, start, start + length);
	}
}

void FoldDiff(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_diff_fold(&styler, start, start + length);
}

const char *const wordLists[] = {nullptr};

}

extern const LexerModule lmDiff(SCLEX_DIFF, LexDiff, "diff", FoldDiff, wordLists);
