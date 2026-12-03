// Lexilla adapter for X12 by Iain Clarke, IMCSoft and Inobiz AB.
// See ../../lexilla/License.txt.

#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "LexerModule.h"
#include "DefaultLexer.h"

using Lexilla::DefaultLexer;
using Lexilla::LexerModule;
using Scintilla::IDocument;
using Scintilla::ILexer5;

struct X12State;

extern "C" {
X12State *notex_x12_create();
void notex_x12_destroy(X12State *);
void notex_x12_lex(X12State *, IDocument *, Sci_Position, Sci_Position, Sci_Position);
void notex_x12_fold(const X12State *, IDocument *, Sci_Position, Sci_Position, Sci_Position);

unsigned char notex_x12_byte(const IDocument *document, Sci_Position position) {
	char byte = 0;
	document->GetCharRange(&byte, position, 1);
	return static_cast<unsigned char>(byte);
}

void notex_x12_start(IDocument *document, Sci_Position position) {
	document->StartStyling(position);
}

void notex_x12_style(IDocument *document, Sci_Position length, int style) {
	document->SetStyleFor(length, static_cast<char>(style));
}

Sci_Position notex_x12_line(const IDocument *document, Sci_Position position) {
	return document->LineFromPosition(position);
}

Sci_Position notex_x12_line_start(const IDocument *document, Sci_Position line) {
	return document->LineStart(line);
}

int notex_x12_level(const IDocument *document, Sci_Position line) {
	return document->GetLevel(line);
}

void notex_x12_set_level(IDocument *document, Sci_Position line, int level) {
	document->SetLevel(line, level);
}
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, const IDocument *document) {
	const auto size = static_cast<Sci_PositionU>(document->Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

class LexerX12 final : public DefaultLexer {
	X12State *state = notex_x12_create();
	bool fold = false;

public:
	LexerX12() : DefaultLexer("x12", SCLEX_X12) {}
	LexerX12(const LexerX12 &) = delete;
	LexerX12 &operator=(const LexerX12 &) = delete;

	~LexerX12() override {
		notex_x12_destroy(state);
	}

	static ILexer5 *Factory() {
		return new LexerX12;
	}

	const char *SCI_METHOD PropertyNames() override {
		return "fold";
	}

	int SCI_METHOD PropertyType(const char *) override {
		return SC_TYPE_BOOLEAN;
	}

	const char *SCI_METHOD DescribeProperty(const char *name) override {
		return std::string_view(name) == "fold" ? "Whether to apply folding to document or not" : "";
	}

	Sci_Position SCI_METHOD PropertySet(const char *key, const char *value) override {
		if (std::string_view(key) != "fold")
			return -1;
		fold = std::string_view(value) != "0";
		return 0;
	}

	const char *SCI_METHOD PropertyGet(const char *) override {
		return "";
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (!Valid(start, length, document))
			return;
		const auto first = static_cast<Sci_Position>(start);
		notex_x12_lex(state, document, first, first + length, document->Length());
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (!fold || !Valid(start, length, document))
			return;
		const auto first = static_cast<Sci_Position>(start);
		notex_x12_fold(state, document, first, first + length, document->Length());
	}
};
}

extern const LexerModule lmX12(SCLEX_X12, LexerX12::Factory, "x12");
