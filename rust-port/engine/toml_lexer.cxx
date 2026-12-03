// Adapts Lexilla's document and StyleContext ABIs to the Rust TOML lexer.
// Based on LexTOML.cxx by Zufu Liu and Jiri Techet. See ../../lexilla/License.txt.

#include <algorithm>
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

struct TomlCursor {
	Sci_PositionU position;
	Sci_Position line;
	Sci_PositionU nextLineStart;
	int state;
	int previous;
	int current;
	int next;
	int flags;
};

namespace {

TomlCursor Cursor(const StyleContext &context) {
	return {context.currentPos, static_cast<Sci_Position>(context.currentLine),
		static_cast<Sci_PositionU>(context.lineStartNext),
		context.state, context.chPrev, context.ch, context.chNext,
		(context.atLineStart ? 1 : 0) | (context.atLineEnd ? 2 : 0) | (context.More() ? 4 : 0)};
}

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

}

extern "C" {
void notex_toml_lex(StyleContext *context, Accessor *styler, TomlCursor *cursor, const WordList *keywords);
void notex_toml_fold(Accessor *styler, Sci_Position start, Sci_Position end, Sci_Position documentEnd);

void notex_toml_forward(StyleContext *context, TomlCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Cursor(*context);
}

void notex_toml_state(StyleContext *context, int style, int paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

void notex_toml_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	const auto size = static_cast<Sci_PositionU>(styler->Length());
	const auto available = start < size ? std::min(count, size - start) : 0;
	if (available)
		styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, available);
	std::fill(text + available, text + count, 0);
}

int notex_toml_keyword(StyleContext *context, const WordList *keywords) {
	char word[8];
	context->GetCurrentLowered(word, sizeof(word));
	return keywords->InList(word);
}

Sci_Position notex_toml_line(Accessor *styler, Sci_Position position) {
	return styler->GetLine(position);
}

int notex_toml_line_state(Accessor *styler, Sci_Position line) {
	return styler->GetLineState(line);
}

void notex_toml_set_line_state(Accessor *styler, Sci_Position line, int state) {
	styler->SetLineState(line, state);
}

int notex_toml_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_toml_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

void LexTOML(Sci_PositionU start, Sci_Position length, int style, WordList *keywords[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		StyleContext context(start, length, style == SCE_TOML_STRINGEOL ? SCE_TOML_DEFAULT : style, styler);
		TomlCursor cursor = Cursor(context);
		notex_toml_lex(&context, &styler, &cursor, keywords[0]);
		context.Complete();
	}
}

void FoldTOML(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_toml_fold(&styler, start, start + length, styler.Length());
}

const char *const wordLists[] = {"Keywords", nullptr};

}

extern const LexerModule lmTOML(SCLEX_TOML, LexTOML, "toml", FoldTOML, wordLists);
