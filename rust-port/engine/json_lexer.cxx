// Adapts Lexilla's ILexer5 and StyleContext ABIs to the Rust JSON lexer.
// Based on LexJSON.cxx by nkmathew. See ../../lexilla/License.txt.

#include <algorithm>
#include <cassert>
#include <functional>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "StyleContext.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "DefaultLexer.h"

using namespace Lexilla;
using namespace Scintilla;

struct JsonState {
	int escapeDigits = 0;
	int iriColons = 0;
	int iriInvalid = 0;
};

struct JsonCursor {
	Sci_PositionU position;
	int state;
	int previous;
	int current;
	int next;
	int flags;
};

namespace {

JsonCursor Cursor(const StyleContext &context) {
	return {context.currentPos, context.state, context.chPrev, context.ch, context.chNext,
		(context.atLineStart ? 1 : 0) | (context.atLineEnd ? 2 : 0) |
		(context.MatchLineEnd() ? 4 : 0) | (context.More() ? 8 : 0)};
}

bool ValidRange(Sci_PositionU start, Sci_Position length, const LexAccessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

}

extern "C" {
void notex_json_lex(StyleContext *context, LexAccessor *styler, JsonCursor *cursor, JsonState *state,
	const WordList *keywords, const WordList *keywordsLD, int escapeSequence, int allowComments);
void notex_json_fold(LexAccessor *styler, Sci_PositionU start, Sci_PositionU end, int compact);

void notex_json_forward(StyleContext *context, JsonCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Cursor(*context);
}

void notex_json_state(StyleContext *context, int style, int paint) {
	if (paint)
		context->SetState(style);
	else
		context->ChangeState(style);
}

void notex_json_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count,
	unsigned char *text, Sci_PositionU styleCount, unsigned char *styles) {
	const auto size = static_cast<Sci_PositionU>(styler->Length());
	const auto available = start < size ? std::min(count, size - start) : 0;
	if (available)
		styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, available);
	std::fill(text + available, text + count, 0);
	for (Sci_PositionU i = 0; i < styleCount; ++i)
		styles[i] = static_cast<unsigned char>(styler->StyleIndexAt(start + i));
}

int notex_json_word(const WordList *words, const char *word) {
	return words->InList(word);
}

Sci_Position notex_json_line(LexAccessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

int notex_json_level(LexAccessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_json_set_level(LexAccessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

const char *const wordListDescriptions[] = {"JSON Keywords", "JSON-LD Keywords", nullptr};

struct Options {
	bool compact = false;
	bool fold = false;
	bool allowComments = false;
	bool escapeSequence = false;
};

struct JsonOptions : OptionSet<Options> {
	JsonOptions() {
		DefineProperty("lexer.json.escape.sequence", &Options::escapeSequence,
			"Set to 1 to enable highlighting of escape sequences in strings");
		DefineProperty("lexer.json.allow.comments", &Options::allowComments,
			"Set to 1 to enable highlighting of line/block comments in JSON");
		DefineProperty("fold.compact", &Options::compact);
		DefineProperty("fold", &Options::fold);
		DefineWordListSets(wordListDescriptions);
	}
};

class RustJson final : public DefaultLexer {
	Options options;
	JsonOptions properties;
	WordList words[2];
	JsonState state;

public:
	RustJson() : DefaultLexer("json", SCLEX_JSON) {}

	const char *SCI_METHOD PropertyNames() override { return properties.PropertyNames(); }
	int SCI_METHOD PropertyType(const char *name) override { return properties.PropertyType(name); }
	const char *SCI_METHOD DescribeProperty(const char *name) override { return properties.DescribeProperty(name); }
	Sci_Position SCI_METHOD PropertySet(const char *key, const char *value) override {
		return properties.PropertySet(&options, key, value) ? 0 : -1;
	}
	const char *SCI_METHOD PropertyGet(const char *key) override { return properties.PropertyGet(key); }
	const char *SCI_METHOD DescribeWordListSets() override { return properties.DescribeWordListSets(); }

	Sci_Position SCI_METHOD WordListSet(int slot, const char *value) override {
		return slot >= 0 && slot < 2 && words[slot].Set(value) ? 0 : -1;
	}

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int initStyle, IDocument *document) override {
		LexAccessor styler(document);
		const auto size = static_cast<Sci_PositionU>(styler.Length());
		if (start <= size && length >= 0) {
			const auto count = std::min(static_cast<Sci_PositionU>(length), size - start);
			StyleContext context(start, count, initStyle, styler);
			JsonCursor cursor = Cursor(context);
			notex_json_lex(&context, &styler, &cursor, &state, &words[0], &words[1],
				options.escapeSequence, options.allowComments);
			context.Complete();
		}
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (options.fold) {
			LexAccessor styler(document);
			if (ValidRange(start, length, styler))
				notex_json_fold(&styler, start, start + length, options.compact);
		}
	}

	static ILexer5 *Create() { return new RustJson; }
};

}

extern const LexerModule lmJSON(SCLEX_JSON, RustJson::Create, "json", wordListDescriptions);
