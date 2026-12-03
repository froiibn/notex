// Adapts Lexilla's C++ document ABI to the Rust CMake lexer.
// Copyright 2007 by Cristian Adam. See ../../lexilla/License.txt.

#include <algorithm>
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
void notex_cmake_lex(Accessor *styler, Sci_PositionU start, Sci_PositionU end, Sci_PositionU documentEnd,
	int style, const WordList *commands, const WordList *parameters, const WordList *user);
void notex_cmake_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU end, Sci_PositionU documentEnd, int foldAtElse);

void notex_cmake_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count);
}

int notex_cmake_word(const WordList *words, const char *word) {
	return words->InList(word);
}

void notex_cmake_colour_to(Accessor *styler, Sci_PositionU end, int style) {
	styler->ColourTo(end - 1, style);
}

Sci_Position notex_cmake_line(Accessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

Sci_PositionU notex_cmake_line_start(Accessor *styler, Sci_Position line) {
	return styler->LineStart(line);
}

int notex_cmake_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_cmake_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, Sci_PositionU size) noexcept {
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexCMake(Sci_PositionU start, Sci_Position length, int, WordList *keywords[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (ValidRange(start, length, size)) {
		const int style = start > 0 ? styler.StyleAt(start - 1) : SCE_CMAKE_DEFAULT;
		styler.StartAt(start);
		styler.GetLine(start);
		styler.StartSegment(start);
		notex_cmake_lex(&styler, start, start + length, size, style, keywords[0], keywords[1], keywords[2]);
	}
}

void FoldCMake(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (ValidRange(start, length, size) && styler.GetPropertyInt("fold") != 0) {
		notex_cmake_fold(&styler, start, start + length, size,
			styler.GetPropertyInt("fold.at.else", 0) == 1);
	}
}

const char *const wordLists[] = {"Commands", "Parameters", "UserDefined", nullptr};

}

extern const LexerModule lmCmake(SCLEX_CMAKE, LexCMake, "cmake", FoldCMake, wordLists);
