// Lexilla adapter for MSSQL by Filip Yaghob. See ../../lexilla/License.txt.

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
void notex_mssql_lex(Accessor *, WordList *const *, Sci_Position, Sci_Position, int, bool);
void notex_mssql_fold(Accessor *, Sci_Position, Sci_Position, bool, bool);

unsigned char notex_mssql_byte(Accessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

bool notex_mssql_lead(Accessor *accessor, unsigned char byte) {
	return accessor->IsLeadByte(static_cast<char>(byte));
}

bool notex_mssql_word(WordList *const *words, size_t index, const unsigned char *token) {
	return words[index]->InList(reinterpret_cast<const char *>(token));
}

void notex_mssql_paint(Accessor *accessor, Sci_Position end, int style) {
	accessor->ColourTo(end, style);
}

int notex_mssql_style(Accessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_mssql_line(Accessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_mssql_line_state(Accessor *accessor, Sci_Position line) {
	return accessor->GetLineState(line);
}

void notex_mssql_set_line_state(Accessor *accessor, Sci_Position line, int state) {
	accessor->SetLineState(line, state);
}

Sci_Position notex_mssql_line_start(Accessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

int notex_mssql_indent(Accessor *accessor, Sci_Position line) {
	int flags = 0;
	return accessor->IndentAmount(line, &flags);
}

int notex_mssql_level(Accessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_mssql_set_level(Accessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

void LexMssql(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	accessor.StartAt(start);
	accessor.StartSegment(start);
	const auto first = static_cast<Sci_Position>(start);
	notex_mssql_lex(&accessor, words, first, first + length, initial, accessor.GetPropertyInt("fold") != 0);
}

void FoldMssql(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &accessor) {
	if (!Valid(start, length, accessor))
		return;
	const auto first = static_cast<Sci_Position>(start);
	notex_mssql_fold(&accessor, first, first + length, accessor.GetPropertyInt("fold.comment") != 0,
		accessor.GetPropertyInt("fold.compact", 1) != 0);
}

constexpr const char *descriptions[] = {"Statements", "Data Types", "System tables", "Global variables",
	"Functions", "System Stored Procedures", "Operators", nullptr};
}

extern const LexerModule lmMSSQL(SCLEX_MSSQL, LexMssql, "mssql", FoldMssql, descriptions);
