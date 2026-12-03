// Adapts Lexilla's C++ document and word list ABI to the Rust Batch lexer.
// Copyright 1998-2001 by Neil Hodgson. See ../../lexilla/License.txt.

#include <cassert>
#include <iterator>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "LexerModule.h"
#include "DefaultLexer.h"

using Lexilla::DefaultLexer;
using Lexilla::LexAccessor;
using Lexilla::LexerModule;
using Lexilla::WordList;

extern "C" {
void notex_batch_lex(LexAccessor *styler, const WordList *words, Sci_PositionU start, Sci_PositionU end);

void notex_batch_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
	const bool hasNext = start + count < static_cast<Sci_PositionU>(styler->Length());
	styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, count + hasNext);
	if (!hasNext)
		text[count] = 0;
}

unsigned char notex_batch_byte(LexAccessor *styler, Sci_PositionU position) {
	return styler->SafeGetCharAt(position);
}

Sci_Position notex_batch_line(LexAccessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

Sci_PositionU notex_batch_line_start(LexAccessor *styler, Sci_Position line) {
	return styler->LineStart(line);
}

void notex_batch_start(LexAccessor *styler, Sci_PositionU position) {
	styler->StartAt(position);
	styler->StartSegment(position);
}

void notex_batch_colour_to(LexAccessor *styler, Sci_PositionU end, int style) {
	if (end > styler->GetStartSegment())
		styler->ColourTo(end - 1, style);
}

bool notex_batch_in_words(const WordList *words, unsigned int slot, const char *word, Sci_PositionU length) {
	return words[slot].InList(std::string_view(word, length));
}

bool notex_batch_has_external(const WordList *words) {
	return static_cast<bool>(words[1]);
}
}

namespace {

const char *const wordLists[] = {"Internal Commands", "External Commands", nullptr};

const Lexilla::LexicalClass lexicalClasses[] = {
	{0, "SCE_BAT_DEFAULT", "default", "White space"},
	{1, "SCE_BAT_COMMENT", "comment", "Line comment"},
	{2, "SCE_BAT_WORD", "keyword", "Keyword"},
	{3, "SCE_BAT_LABEL", "label", "Label"},
	{4, "SCE_BAT_HIDE", "preprocessor", "Hide line @"},
	{5, "SCE_BAT_COMMAND", "identifier", "Command"},
	{6, "SCE_BAT_IDENTIFIER", "identifier", "Identifier"},
	{7, "SCE_BAT_OPERATOR", "operator", "Operator"},
	{8, "SCE_BAT_AFTER_LABEL", "comment", "After label"},
};

class BatchLexer final : public DefaultLexer {
	WordList words[2];

public:
	BatchLexer() : DefaultLexer("batch", SCLEX_BATCH, lexicalClasses, std::size(lexicalClasses)) {
	}

	const char *SCI_METHOD DescribeWordListSets() override {
		return "Internal Commands\nExternal Commands";
	}

	Sci_Position SCI_METHOD WordListSet(int slot, const char *value) override {
		return (slot >= 0 && slot < 2 && words[slot].Set(value)) ? 0 : -1;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int, Scintilla::IDocument *document) override {
		LexAccessor styler(document);
		const auto size = static_cast<Sci_PositionU>(styler.Length());
		if (start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start) {
			notex_batch_lex(&styler, words, start, start + length);
			styler.Flush();
		}
	}
};

Scintilla::ILexer5 *CreateBatchLexer() {
	return new BatchLexer();
}

}

extern const LexerModule lmBatch(SCLEX_BATCH, CreateBatchLexer, "batch", wordLists);
