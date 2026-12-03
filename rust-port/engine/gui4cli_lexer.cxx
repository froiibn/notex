// Lexilla adapter for Gui4Cli. See ../../lexilla/License.txt.
// Original author d. Keletsekis. Copyright 1998–2002 Neil Hodgson.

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

struct Gui4CliCursor {
	int current;
	int next;
	int state;
	bool more;
};

namespace {
Gui4CliCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_gui4cli_lex(StyleContext *context, Accessor *accessor, Gui4CliCursor *cursor, WordList *const *words);
void notex_gui4cli_fold(Accessor *accessor, Sci_Position start, Sci_Position end, bool compact);

void notex_gui4cli_advance(StyleContext *context, Gui4CliCursor *cursor) {
	context->Forward();
	*cursor = Snapshot(*context);
}

void notex_gui4cli_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

void notex_gui4cli_paint(StyleContext *context, Accessor *accessor, Sci_Position offset, int style) {
	accessor->ColourTo(context->currentPos + offset, style);
}

int notex_gui4cli_word(const unsigned char *token, WordList *const *words) {
	constexpr int order[] = {0, 2, 3, 4, 1};
	constexpr int styles[] = {SCE_GC_GLOBAL, SCE_GC_EVENT, SCE_GC_ATTRIBUTE, SCE_GC_CONTROL, SCE_GC_COMMAND};
	const auto word = reinterpret_cast<const char *>(token);
	for (const int index : order) {
		if (words[index]->InList(word))
			return styles[index];
	}
	return SCE_GC_DEFAULT;
}

unsigned char notex_gui4cli_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_gui4cli_style_at(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_gui4cli_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_gui4cli_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_gui4cli_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
void LexGui4Cli(Sci_PositionU start, Sci_Position length, int style, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	StyleContext context(start, length, style, accessor);
	Gui4CliCursor cursor = Snapshot(context);
	notex_gui4cli_lex(&context, &accessor, &cursor, words);
	context.Complete();
}

void FoldGui4Cli(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_gui4cli_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {
	"Globals", "Events", "Attributes", "Control", "Commands", nullptr,
};
}

extern const LexerModule lmGui4Cli(SCLEX_GUI4CLI, LexGui4Cli, "gui4cli", FoldGui4Cli, descriptions);
