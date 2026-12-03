// Adapts Lexilla's C++ document ABI to the Rust properties lexer.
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
void notex_props_lex(Accessor *styler, Sci_PositionU start, Sci_PositionU end, int allowSpaces);
void notex_props_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU end, int compact);

void notex_props_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                     unsigned char *text, unsigned char *styles) {
	const Sci_PositionU end = start + count;
	const bool hasNext = end < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(
		reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
	if (styles) {
		for (Sci_PositionU i = 0; i < count; ++i)
			styles[i] = static_cast<unsigned char>(styler->StyleIndexAt(start + i));
	}
}

void notex_props_colour_to(Accessor *styler, Sci_PositionU end, int style) {
	if (end > styler->GetStartSegment())
		styler->ColourTo(end - 1, style);
}

Sci_Position notex_props_line(Accessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

int notex_props_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_props_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexProps(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		styler.StartAt(start);
		styler.StartSegment(start);
		notex_props_lex(&styler, start, start + length,
			styler.GetPropertyInt("lexer.props.allow.initial.spaces", 1));
	}
}

void FoldProps(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_props_fold(&styler, start, start + length, styler.GetPropertyInt("fold.compact", 1));
}

const char *const wordLists[] = {nullptr};

}

// Keeps the original catalogue name, numeric ID, and LexerSimple metadata.
extern const LexerModule lmProps(SCLEX_PROPERTIES, LexProps, "props", FoldProps, wordLists);
