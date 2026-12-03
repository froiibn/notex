// Adapts Lexilla's ILexer5 and StyleContext ABIs to the Rust Registry lexer.
// Based on LexRegistry.cxx by nkmathew. See ../../lexilla/License.txt.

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
#include "LexAccessor.h"
#include "StyleContext.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "DefaultLexer.h"

using namespace Lexilla;
using namespace Scintilla;

struct RegistryCursor {
	Sci_PositionU position;
	int state;
	int previous;
	int current;
	int next;
	int flags;
};

namespace {

RegistryCursor Cursor(const StyleContext &context) {
	return {context.currentPos, context.state, context.chPrev, context.ch, context.chNext,
		(context.atLineStart ? 1 : 0) | (context.atLineEnd ? 2 : 0) | (context.More() ? 4 : 0)};
}

bool ValidRange(Sci_PositionU start, Sci_Position length, const LexAccessor &styler) noexcept {
	const auto size = static_cast<Sci_PositionU>(styler.Length());
	return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}

}

extern "C" {
void notex_registry_lex(StyleContext *context, LexAccessor *styler, RegistryCursor *cursor);
void notex_registry_fold(LexAccessor *styler, Sci_PositionU start, Sci_PositionU end, int compact);

void notex_registry_forward(StyleContext *context, RegistryCursor *cursor, int style) {
	if (style < 0)
		context->Forward();
	else
		context->ForwardSetState(style);
	*cursor = Cursor(*context);
}

void notex_registry_state(StyleContext *context, int style) {
	context->SetState(style);
}

void notex_registry_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count,
	unsigned char *text, Sci_PositionU styleCount, unsigned char *styles) {
	const auto size = static_cast<Sci_PositionU>(styler->Length());
	const auto available = start < size ? std::min(count, size - start) : 0;
	if (available)
		styler->MultiByteAccess()->GetCharRange(reinterpret_cast<char *>(text), start, available);
	std::fill(text + available, text + count, 0);
	for (Sci_PositionU i = 0; i < styleCount; ++i)
		styles[i] = static_cast<unsigned char>(styler->StyleIndexAt(start + i));
}

Sci_Position notex_registry_line(LexAccessor *styler, Sci_PositionU position) {
	return styler->GetLine(position);
}

int notex_registry_level(LexAccessor *styler, Sci_Position line) {
	return styler->LevelAt(line);
}

void notex_registry_set_level(LexAccessor *styler, Sci_Position line, int level) {
	styler->SetLevel(line, level);
}
}

namespace {

const char *const wordListDescriptions[] = {nullptr};

struct Options {
	bool compact = false;
	bool fold = false;
};

struct RegistryOptions : OptionSet<Options> {
	RegistryOptions() {
		DefineProperty("fold.compact", &Options::compact);
		DefineProperty("fold", &Options::fold);
		DefineWordListSets(wordListDescriptions);
	}
};

class RustRegistry final : public DefaultLexer {
	Options options;
	RegistryOptions properties;

public:
	RustRegistry() : DefaultLexer("registry", SCLEX_REGISTRY) {}

	const char *SCI_METHOD PropertyNames() override { return properties.PropertyNames(); }
	int SCI_METHOD PropertyType(const char *name) override { return properties.PropertyType(name); }
	const char *SCI_METHOD DescribeProperty(const char *name) override { return properties.DescribeProperty(name); }
	Sci_Position SCI_METHOD PropertySet(const char *key, const char *value) override {
		return properties.PropertySet(&options, key, value) ? 0 : -1;
	}
	const char *SCI_METHOD PropertyGet(const char *key) override { return properties.PropertyGet(key); }
	const char *SCI_METHOD DescribeWordListSets() override { return properties.DescribeWordListSets(); }

	void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int initStyle, IDocument *document) override {
		LexAccessor styler(document);
		const auto size = static_cast<Sci_PositionU>(styler.Length());
		if (start <= size && length >= 0) {
			const auto count = std::min(static_cast<Sci_PositionU>(length), size - start);
			StyleContext context(start, count, initStyle, styler);
			RegistryCursor cursor = Cursor(context);
			notex_registry_lex(&context, &styler, &cursor);
			context.Complete();
		}
	}

	void SCI_METHOD Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) override {
		if (options.fold) {
			LexAccessor styler(document);
			if (ValidRange(start, length, styler))
				notex_registry_fold(&styler, start, start + length, options.compact);
		}
	}

	static ILexer5 *Create() { return new RustRegistry; }
};

}

extern const LexerModule lmRegistry(SCLEX_REGISTRY, RustRegistry::Create, "registry", wordListDescriptions);
