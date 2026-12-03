// Adapts Lexilla's native lexer ABI to the Rust Inno Setup lexer.
// Based on LexInno.cxx by Friedrich Vedder and Michael Heath.
// See ../../lexilla/License.txt.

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
void notex_inno_lex(Accessor *styler, WordList *words[], Sci_PositionU start, Sci_PositionU end,
                   Sci_PositionU size);
void notex_inno_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU end, Sci_PositionU size);

void notex_inno_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count);
}

bool notex_inno_lead(Accessor *styler, unsigned char ch) {
	return styler->IsLeadByte(static_cast<char>(ch));
}

void notex_inno_colour(Accessor *styler, Sci_PositionU end, int style) {
	if (end > styler->GetStartSegment())
		styler->ColourTo(end - 1, style);
}

bool notex_inno_in_words(WordList *words[], unsigned int slot, const char *word, Sci_PositionU length) {
	return words[slot]->InList(std::string_view(word, length));
}

int notex_inno_style_at(Accessor *styler, Sci_PositionU pos) {
	return styler->StyleAt(pos);
}

Sci_Position notex_inno_line(Accessor *styler, Sci_PositionU pos) {
	return styler->GetLine(pos);
}

int notex_inno_line_state(Accessor *styler, Sci_Position line) {
	return styler->GetLineState(line);
}

void notex_inno_set_line_state(Accessor *styler, Sci_Position line, int state) {
	styler->SetLineState(line, state);
}

int notex_inno_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_inno_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, Sci_PositionU size) {
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexInno(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (ValidRange(start, length, size)) {
		styler.StartAt(start);
		styler.StartSegment(start);
		notex_inno_lex(&styler, words, start, start + length, size);
	}
}

void FoldInno(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	if (ValidRange(start, length, size))
		notex_inno_fold(&styler, start, start + length, size);
}

const char *const wordLists[] = {
	"Sections",
	"Keywords",
	"Parameters",
	"Preprocessor directives",
	"Pascal keywords",
	"User defined keywords",
	nullptr,
};

}

extern const LexerModule lmInno(SCLEX_INNOSETUP, LexInno, "inno", FoldInno, wordLists);
