// Lexilla adapter for MMIX assembly. See ../../lexilla/License.txt.
// Original copyright 1998–2003 by Neil Hodgson, written by Christoph Hösler.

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

struct MmixCursor {
	int character;
	int next;
	int state;
	bool lineStart;
	bool lineEnd;
	bool more;
};

namespace {
MmixCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_mmix_lex(StyleContext *context, MmixCursor *cursor, WordList *const *words);

void notex_mmix_advance(StyleContext *context, MmixCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_mmix_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_mmix_word(StyleContext *context, WordList *const *words, bool opcode) {
	char buffer[100];
	context->GetCurrent(buffer, sizeof(buffer));
	if (opcode)
		return words[0]->InList(buffer) ? 1 : 0;
	const char *word = buffer + (buffer[0] == ':');
	if (words[1]->InList(word))
		return 1;
	return words[2]->InList(word) ? 2 : 0;
}
}

namespace {
void LexMmix(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	StyleContext context(start, length, style, accessor);
	MmixCursor cursor = Snapshot(context);
	notex_mmix_lex(&context, &cursor, words);
	context.Complete();
}

const char *const descriptions[] = {"Operation Codes", "Special Register", "Predefined Symbols", nullptr};
}

extern const LexerModule lmMMIXAL(SCLEX_MMIXAL, LexMmix, "mmixal", nullptr, descriptions);
