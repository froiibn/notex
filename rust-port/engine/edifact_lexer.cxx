// Lexilla adapter for EDIFACT by Iain Clarke, IMCSoft and Inobiz AB.
// See ../../lexilla/License.txt.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "LexAccessor.h"
#include "LexerModule.h"
#include "DefaultLexer.h"

using Lexilla::DefaultLexer;
using Lexilla::LexAccessor;
using Lexilla::LexerModule;
using Scintilla::IDocument;
using Scintilla::ILexer5;

struct Separators {
	unsigned char component = ':';
	unsigned char element = '+';
	unsigned char release = '?';
	unsigned char segment = '\'';
};

extern "C" {
void notex_edifact_lex(LexAccessor *, Separators *, Sci_Position, Sci_Position, Sci_Position, bool);
void notex_edifact_fold(LexAccessor *, const Separators *, Sci_Position, Sci_Position, Sci_Position);

unsigned char notex_edifact_byte(LexAccessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

void notex_edifact_start(LexAccessor *accessor, Sci_Position position) {
	accessor->Flush();
	accessor->StartAt(position);
	accessor->StartSegment(position);
}

void notex_edifact_paint(LexAccessor *accessor, Sci_Position position, int style) {
	accessor->ColourTo(position, style);
}

Sci_Position notex_edifact_line(LexAccessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_edifact_level(LexAccessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_edifact_set_level(LexAccessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, const IDocument *document) {
	const auto size = static_cast<Sci_PositionU>(document->Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

class LexerEdifact final : public DefaultLexer {
	Separators separators;
	bool fold = false;
	bool highlightAllUN = false;
	std::string propertyValue;

	static constexpr std::string_view highlight = "lexer.edifact.highlight.un.all";

public:
	LexerEdifact() : DefaultLexer("edifact", SCLEX_EDIFACT) {}

	static ILexer5 *Factory() {
		return new LexerEdifact;
	}

	const char *SCI_METHOD PropertyNames() override {
		return "fold\nlexer.edifact.highlight.un.all";
	}

	int SCI_METHOD PropertyType(const char *) override {
		return SC_TYPE_BOOLEAN;
	}

	const char *SCI_METHOD DescribeProperty(const char *name) override {
		const std::string_view key(name);
		if (key == "fold")
			return "Whether to apply folding to document or not";
		if (key == highlight)
			return "Whether to apply UN* highlighting to all UN segments, or just to UNH";
		return nullptr;
	}

	Sci_Position SCI_METHOD PropertySet(const char *name, const char *value) override {
		const std::string_view key(name);
		const bool enabled = std::string_view(value) != "0";
		if (key == "fold")
			fold = enabled;
		else if (key == highlight)
			highlightAllUN = enabled;
		else
			return -1;
		return 0;
	}

	const char *SCI_METHOD PropertyGet(const char *name) override {
		const std::string_view key(name);
		if (key == "fold")
			propertyValue = fold ? "1" : "0";
		else if (key == highlight)
			propertyValue = highlightAllUN ? "1" : "0";
		else
			propertyValue.clear();
		return propertyValue.c_str();
	}

	const char *SCI_METHOD DescribeWordListSets() override {
		return nullptr;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (!Valid(start, length, document))
			return;
		LexAccessor accessor(document);
		const auto first = static_cast<Sci_Position>(start);
		notex_edifact_lex(&accessor, &separators, first, first + length, document->Length(), highlightAllUN);
		accessor.Flush();
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (!fold || !Valid(start, length, document))
			return;
		LexAccessor accessor(document);
		const auto first = static_cast<Sci_Position>(start);
		notex_edifact_fold(&accessor, &separators, first, first + length, document->Length());
	}
};
}

extern const LexerModule lmEDIFACT(SCLEX_EDIFACT, LexerEdifact::Factory, "edifact");
