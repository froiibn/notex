// Lexilla adapter for A68k by Martial Demolins.
// See ../../lexilla/License.txt.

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

struct A68kCursor {
	int current;
	int previous;
	int next;
	int state;
	bool lineStart;
	bool more;
};

namespace {
A68kCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chPrev, context.chNext, context.state, context.atLineStart, context.More()};
}
}

extern "C" {
void notex_a68k_lex(StyleContext *, A68kCursor *, WordList *const *);

void notex_a68k_advance(StyleContext *context, A68kCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_a68k_state(StyleContext *context, A68kCursor *cursor, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
	*cursor = Snapshot(*context);
}

void notex_a68k_token(StyleContext *context, unsigned char *buffer, size_t size, bool lower) {
	if (lower)
		context->GetCurrentLowered(reinterpret_cast<char *>(buffer), size);
	else
		context->GetCurrent(reinterpret_cast<char *>(buffer), size);
}

bool notex_a68k_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}
}

namespace {
void LexA68k(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	StyleContext context(start, length, initial, accessor);
	auto cursor = Snapshot(context);
	notex_a68k_lex(&context, &cursor, words);
	context.Complete();
}

constexpr const char *descriptions[] = {
	"CPU instructions", "Registers", "Directives", "Extended instructions",
	"Comment special words", "Doxygen keywords", nullptr,
};
}

extern const LexerModule lmA68k(SCLEX_A68K, LexA68k, "a68k", nullptr, descriptions);

