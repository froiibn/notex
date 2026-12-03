// Adapts Lexilla's C++ document and word list ABI to the Rust Makefile lexer.
// Copyright 1998-2001 by Neil Hodgson. See ../../lexilla/License.txt.

#include <cassert>
#include <iterator>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "DefaultLexer.h"

using Lexilla::Accessor;
using Lexilla::DefaultLexer;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_make_lex(Accessor *styler, const WordList *directives,
                    Sci_PositionU start, Sci_PositionU end);

void notex_make_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
}

void notex_make_colour_to(Accessor *styler, Sci_PositionU end, int style) {
	if (end > styler->GetStartSegment())
		styler->ColourTo(end - 1, style);
}

bool notex_make_is_directive(const WordList *directives, const char *word, Sci_PositionU length) {
	return directives->InList(std::string_view(word, length));
}
}

namespace {

const char *const wordLists[] = {"Directives", nullptr};

const Lexilla::LexicalClass lexicalClasses[] = {
	{0, "SCE_MAKE_DEFAULT", "default", "White space"},
	{1, "SCE_MAKE_COMMENT", "comment", "Comment"},
	{2, "SCE_MAKE_PREPROCESSOR", "preprocessor", "Preprocessor"},
	{3, "SCE_MAKE_IDENTIFIER", "identifier", "Identifiers"},
	{4, "SCE_MAKE_OPERATOR", "operator", "Operator"},
	{5, "SCE_MAKE_TARGET", "identifier", "Identifiers"},
	{6, "", "unused", ""},
	{7, "", "unused", ""},
	{8, "", "unused", ""},
	{9, "SCE_MAKE_IDEOL", "error identifier", "Incomplete identifier reference"},
};

class MakeLexer final : public DefaultLexer {
	WordList directives;

public:
	MakeLexer() : DefaultLexer("makefile", SCLEX_MAKEFILE, lexicalClasses, std::size(lexicalClasses)) {
	}

	const char *SCI_METHOD DescribeWordListSets() override {
		return wordLists[0];
	}

	Sci_Position SCI_METHOD WordListSet(int index, const char *words) override {
		return (index == 0 && directives.Set(words)) ? 0 : -1;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int, Scintilla::IDocument *document) override {
		Accessor styler(document, nullptr);
		const auto size = static_cast<Sci_PositionU>(styler.Length());
		if (start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start) {
			styler.StartAt(start);
			styler.StartSegment(start);
			notex_make_lex(&styler, &directives, start, start + length);
			styler.Flush();
		}
	}
};

Scintilla::ILexer5 *CreateMakeLexer() {
	return new MakeLexer();
}

}

extern const LexerModule lmMake(SCLEX_MAKEFILE, CreateMakeLexer, "makefile", wordLists);
