// Adapts Lexilla's document and StyleContext ABIs to the Rust PowerShell lexer.
// Copyright 2008 by Tim Gerundt. See ../../lexilla/License.txt.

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

struct PowerShellCursor {
	Sci_PositionU position;
	int previous;
	int current;
	int next;
	int style;
	int flags;
};

namespace {

PowerShellCursor Cursor(const StyleContext &context) {
	return {context.currentPos, context.chPrev, context.ch, context.chNext, context.state,
		(context.atLineStart ? 1 : 0) | (context.MatchLineEnd() ? 2 : 0) | (context.More() ? 4 : 0)};
}

bool ValidRange(Sci_PositionU start, Sci_Position length, const Accessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

}

extern "C" {
void notex_powershell_lex(StyleContext *context, PowerShellCursor *cursor, WordList *words[]);
void notex_powershell_fold(Accessor *styler, Sci_PositionU start, Sci_PositionU end,
                          int style, int comment, int compact, int atElse);

void notex_powershell_forward(StyleContext *context, PowerShellCursor *cursor, int count, int style) {
	context->Forward(count);
	if (style >= 0)
		context->SetState(style);
	*cursor = Cursor(*context);
}

void notex_powershell_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_powershell_keyword(StyleContext *context, WordList *words[], int start, int end, int skip) {
	char token[100]{};
	context->GetCurrentLowered(token, sizeof(token));
	for (int slot = start; slot < end; ++slot) {
		if (words[slot]->InList(token + skip))
			return slot;
	}
	return -1;
}

void notex_powershell_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                          unsigned char *text, unsigned char *styles) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
	for (Sci_PositionU index = 0; index <= count; ++index)
		styles[index] = static_cast<unsigned char>(styler->StyleIndexAt(start + index));
}

unsigned char notex_powershell_byte(Accessor *styler, Sci_PositionU position) {
	return static_cast<unsigned char>(styler->SafeGetCharAt(position));
}

bool notex_powershell_match(Accessor *styler, Sci_PositionU position, const char *word, size_t length) {
	return styler->Match(position, std::string_view(word, length));
}

Sci_Position notex_powershell_line(Accessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

int notex_powershell_level(Accessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_powershell_set_level(Accessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

void LexPowerShell(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &styler) {
	if (ValidRange(start, length, styler)) {
		styler.StartAt(start);
		StyleContext context(start, length, style, styler);
		PowerShellCursor cursor = Cursor(context);
		notex_powershell_lex(&context, &cursor, words);
		context.Complete();
	}
}

void FoldPowerShell(Sci_PositionU start, Sci_Position length, int style, WordList *[], Accessor &styler) {
	if (ValidRange(start, length, styler))
		notex_powershell_fold(&styler, start, start + length, style,
			styler.GetPropertyInt("fold.comment"), styler.GetPropertyInt("fold.compact", 1),
			styler.GetPropertyInt("fold.at.else"));
}

const char *const wordLists[] = {"Commands", "Cmdlets", "Aliases", "Functions", "User1", "DocComment", nullptr};

}

extern const LexerModule lmPowerShell(SCLEX_POWERSHELL, LexPowerShell, "powershell", FoldPowerShell, wordLists);
