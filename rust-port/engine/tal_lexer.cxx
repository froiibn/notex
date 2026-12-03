// Lexilla adapter for TAL and TACL. See ../../lexilla/License.txt.
// Authors Laurent le Tynevez, Simon Steele, Mathias Rauen and Rod Falck.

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
void notex_tal_lex(Accessor *, WordList *const *, Sci_Position, Sci_Position, Sci_Position, int, bool);
void notex_tal_fold(Accessor *, Sci_Position, Sci_Position, int, bool, bool, bool, bool);

unsigned char notex_tal_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_tal_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

bool notex_tal_word(WordList *const *words, int index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

void notex_tal_paint(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(end, style);
}

int notex_tal_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_tal_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_tal_line_state(Accessor *accessor, Sci_Position line) {
	return accessor->GetLineState(line);
}

void notex_tal_set_line_state(Accessor *accessor, Sci_Position line, int state) {
	accessor->SetLineState(line, state);
}

int notex_tal_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_tal_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

template <bool Tacl>
void LexTal(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_tal_lex(&accessor, words, first, first + length, accessor.Length(), initial, Tacl);
}

template <bool Tacl>
void FoldTal(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_tal_fold(&accessor, first, first + length, initial, Tacl,
		accessor.GetPropertyInt("fold.comment") != 0, accessor.GetPropertyInt("fold.preprocessor") != 0,
		accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *talDescriptions[] = {"Keywords", "Builtins", nullptr};
constexpr const char *taclDescriptions[] = {"Builtins", "Labels", "Commands", nullptr};
}

extern const LexerModule lmTAL(SCLEX_TAL, LexTal<false>, "TAL", FoldTal<false>, talDescriptions);
extern const LexerModule lmTACL(SCLEX_TACL, LexTal<true>, "TACL", FoldTal<true>, taclDescriptions);
