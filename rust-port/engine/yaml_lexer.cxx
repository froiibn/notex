// Adapts Lexilla's C++ document ABI to the Rust YAML lexer.
// Copyright 2003- by Sean O'Dell. See ../../lexilla/License.txt.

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
void notex_yaml_lex(Accessor *styler, const WordList *keywords, Sci_PositionU start, Sci_PositionU end);
void notex_yaml_fold(Accessor *styler, Sci_Position start, Sci_Position end, int foldComments);

void notex_yaml_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
}

void notex_yaml_colour_to(Accessor *styler, Sci_PositionU end, int style) {
	if (end > styler->GetStartSegment())
		styler->ColourTo(end - 1, style);
}

int notex_yaml_in_words(const WordList *keywords, const char *word) {
	return keywords->InList(word);
}

Sci_Position notex_yaml_line(Accessor *styler, Sci_Position position) {
	return styler->GetLine(position);
}

Sci_Position notex_yaml_length(Accessor *styler) {
	return styler->Length();
}

int notex_yaml_line_state(Accessor *styler, Sci_Position line) {
	return styler->GetLineState(line);
}

void notex_yaml_set_line_state(Accessor *styler, Sci_Position line, int state) {
	styler->SetLineState(line, state);
}

int notex_yaml_indent(Accessor *styler, Sci_Position line) {
	int flags = 0;
	return styler->IndentAmount(line, &flags, nullptr);
}

int notex_yaml_comment(Accessor *styler, Sci_Position line) {
	return (*styler)[styler->LineStart(line)] == '#';
}

void notex_yaml_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexYAML(Sci_PositionU start, Sci_Position length, int, WordList *keywords[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		styler.StartAt(start);
		styler.StartSegment(start);
		notex_yaml_lex(&styler, keywords[0], start, start + length);
	}
}

void FoldYAML(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_yaml_fold(&styler, start, start + length, styler.GetPropertyInt("fold.comment.yaml"));
}

const char *const wordLists[] = {"Keywords", nullptr};

}

extern const LexerModule lmYAML(SCLEX_YAML, LexYAML, "yaml", FoldYAML, wordLists);
