// Lexilla adapter for DMIS. See ../../lexilla/License.txt.
// Copyright Neil Hodgson and Andreas Tscharner.

#include <cassert>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "StyleContext.h"
#include "LexerModule.h"
#include "DefaultLexer.h"
#include <array>
#include <cstring>

using Lexilla::LexAccessor;
using Lexilla::LexerModule;
using Lexilla::StyleContext;
using Lexilla::WordList;

struct DmisCursor {
	int current;
	int next;
	int state;
	bool lineEnd;
	bool more;
};

namespace {
DmisCursor Snapshot(const StyleContext &context) {
	return {context.ch, context.chNext, context.state, context.atLineEnd, context.More()};
}

bool Valid(Sci_PositionU start, Sci_Position length, LexAccessor &accessor) {
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
}

extern "C" {
void notex_dmis_lex(StyleContext *context, DmisCursor *cursor, const WordList *words);
void notex_dmis_fold(LexAccessor *accessor, Sci_Position start, Sci_Position end, const WordList *words);

void notex_dmis_advance(StyleContext *context, DmisCursor *cursor) {
	context->Forward();
	*cursor = Snapshot(*context);
}

void notex_dmis_state(StyleContext *context, int style, bool paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

int notex_dmis_word(StyleContext *context, const WordList *words, bool *ifLine) {
	char buffer[100]{};
	context->GetCurrent(buffer, sizeof(buffer) - 1);
	for (char *ch = buffer; *ch; ++ch) {
		if (*ch >= 'a' && *ch <= 'z')
			*ch -= 'a' - 'A';
	}
	int style = words[1].InList(buffer) ? SCE_DMIS_MINORWORD : SCE_DMIS_KEYWORD;
	if (words[0].InList(buffer)) {
		*ifLine = std::strcmp(buffer, "IF") == 0;
		style = SCE_DMIS_MAJORWORD;
	}
	if (words[2].InList(buffer))
		style = SCE_DMIS_UNSUPPORTED_MAJOR;
	if (words[3].InList(buffer))
		style = SCE_DMIS_UNSUPPORTED_MINOR;
	return style;
}

int notex_dmis_fold_delta(const WordList *words, const unsigned char *token) {
	const auto word = reinterpret_cast<const char *>(token);
	return int(words[4].InList(word)) - int(words[5].InList(word));
}

unsigned char notex_dmis_byte(LexAccessor *accessor, Sci_Position position) {
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position));
}

int notex_dmis_style_at(LexAccessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_dmis_line(LexAccessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

int notex_dmis_level(LexAccessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_dmis_set_level(LexAccessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}
}

namespace {
constexpr const char *descriptions[] = {
	"DMIS Major Words", "DMIS Minor Words", "Unsupported DMIS Major Words", "Unsupported DMIS Minor Words",
	"Keywords for code folding start", "Corresponding keywords for code folding end", nullptr,
};

class DmisLexer final : public Lexilla::DefaultLexer {
	std::array<WordList, 6> words;

public:
	DmisLexer() : DefaultLexer("DMIS", SCLEX_DMIS) {}

	const char * SCI_METHOD PropertyNames() override { return nullptr; }
	int SCI_METHOD PropertyType(const char *) override { return -1; }
	const char * SCI_METHOD DescribeProperty(const char *) override { return nullptr; }
	Sci_Position SCI_METHOD PropertySet(const char *, const char *) override { return -1; }
	const char * SCI_METHOD PropertyGet(const char *) override { return nullptr; }

	const char * SCI_METHOD DescribeWordListSets() override {
		return "DMIS Major Words\nDMIS Minor Words\nUnsupported DMIS Major Words\nUnsupported DMIS Minor Words\n"
			"Keywords for code folding start\nCorresponding keywords for code folding end\n";
	}

	Sci_Position SCI_METHOD WordListSet(int index, const char *list) override {
		if (index < 0 || static_cast<size_t>(index) >= words.size())
			return -1;
		words[index].Clear();
		words[index].Set(list);
		return 0;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int style, Scintilla::IDocument *document) override {
		LexAccessor accessor(document);
		if (!Valid(start, length, accessor))
			return;
		StyleContext context(start, length, style, accessor);
		DmisCursor cursor = Snapshot(context);
		notex_dmis_lex(&context, &cursor, words.data());
		context.Complete();
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, Scintilla::IDocument *document) override {
		LexAccessor accessor(document);
		if (!Valid(start, length, accessor))
			return;
		const auto first = static_cast<Sci_Position>(start);
		notex_dmis_fold(&accessor, first, first + length, words.data());
	}

	static Scintilla::ILexer5 *Create() { return new DmisLexer; }
};
}

extern const LexerModule lmDMIS(SCLEX_DMIS, DmisLexer::Create, "DMIS", descriptions);
