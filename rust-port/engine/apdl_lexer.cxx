// Lexilla adapter for APDL. See ../../lexilla/License.txt.
// Original author Hadar Raz. Copyright 1998–2003 Neil Hodgson.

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

struct ApdlCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
	int previous;
};

namespace {
ApdlCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More(), context.chPrev};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_apdl_lex(StyleContext *context, ApdlCursor *cursor, WordList *const *words);
void notex_apdl_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact);

void notex_apdl_advance(StyleContext *context, ApdlCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Snapshot(*context);
}

void notex_apdl_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_apdl_word(StyleContext *context, WordList *const *words) {
	char buffer[100];
	context->GetCurrentLowered(buffer, sizeof(buffer));
	constexpr int order[] = {0, 2, 3, 1, 4, 5};
	constexpr int styles[] = {SCE_APDL_PROCESSOR, SCE_APDL_COMMAND, SCE_APDL_SLASHCOMMAND,
		SCE_APDL_STARCOMMAND, SCE_APDL_ARGUMENT, SCE_APDL_FUNCTION};
	for (const int index : order) {
		if (words[index]->InList(buffer))
			return styles[index];
	}
	return SCE_APDL_WORD;
}

unsigned char notex_apdl_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

Sci_Position notex_apdl_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_apdl_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_apdl_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexApdl(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	StyleContext context(start, length, SCE_APDL_DEFAULT, accessor);
	ApdlCursor cursor = Snapshot(context);
	notex_apdl_lex(&context, &cursor, words);
	context.Complete();
}

void FoldApdl(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_apdl_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {
	"processors", "commands", "slashommands", "starcommands", "arguments", "functions", nullptr,
};
}

extern const LexerModule lmAPDL(SCLEX_APDL, LexApdl, "apdl", FoldApdl, descriptions);
