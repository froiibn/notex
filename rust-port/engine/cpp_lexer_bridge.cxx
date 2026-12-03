// C-family ILexer5 adapter. Original implementation copyright 1998-2005 Neil
// Hodgson with folding contributions by Udo Lechner. See lexilla/License.txt.

#include <algorithm>
#include <cassert>
#include <iterator>
#include <map>
#include <string>
#include <string_view>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "CharacterSet.h"
#include "LexAccessor.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "StyleContext.h"
#include "SubStyles.h"
#include "WordList.h"

using namespace Scintilla;
using namespace Lexilla;

namespace {
constexpr int inactiveFlag = 0x40;
// ORIGINAL_METADATA

struct CppFoldOptions {
	unsigned flags;
	const char *explicitStart;
	const char *explicitEnd;
};

struct CppCursor {
	Sci_Position position;
	Sci_Position line;
	Sci_Position lineEnd;
	Sci_Position lineStartNext;
	Sci_Position width;
	Sci_Position widthNext;
	int state;
	int previous;
	int current;
	int next;
	bool atLineStart;
	bool atLineEnd;
	bool more;
};

using CppWordLookup = int (*)(const void *, int, const char *, size_t);

extern "C" {
void *notex_cpp_create();
void notex_cpp_release(void *);
void notex_cpp_clear_macros(void *);
void notex_cpp_add_macro(void *, const char *, size_t);
void notex_cpp_fold(LexAccessor *, Sci_Position, Sci_Position, int, const CppFoldOptions *);
bool notex_cpp_lex(void *, LexAccessor *, CppCursor *, Sci_Position, unsigned, const void *, CppWordLookup);
}

namespace {
CppCursor SnapshotCpp(const StyleContext &context) {
	return {static_cast<Sci_Position>(context.currentPos), context.currentLine, context.lineEnd,
		context.lineStartNext, context.width, context.widthNext,
		context.state, context.chPrev, context.ch, context.chNext,
		context.atLineStart, context.atLineEnd, context.More()};
}
}

extern "C" {
void notex_cpp_read_bytes(LexAccessor *accessor, Sci_Position position, Sci_Position length, char *bytes) {
	accessor->MultiByteAccess()->GetCharRange(bytes, position, length);
}

int notex_cpp_character(LexAccessor *accessor, Sci_Position position, Sci_Position *width) {
	if (accessor->Encoding() != EncodingType::eightBit)
		return accessor->MultiByteAccess()->GetCharacterAndWidth(position, width);
	*width = 1;
	return static_cast<unsigned char>(accessor->SafeGetCharAt(position, 0));
}

void notex_cpp_colour_to(LexAccessor *accessor, Sci_Position position, int style) {
	accessor->ColourTo(std::min(position, accessor->Length()) - 1, style);
}

Sci_Position notex_cpp_line_end(LexAccessor *accessor, Sci_Position line) {
	return accessor->LineEnd(line);
}

int notex_cpp_buffer_style(LexAccessor *accessor, Sci_Position position) {
	accessor->Flush();
	return accessor->StyleAt(position);
}

unsigned char notex_cpp_byte(LexAccessor *accessor, Sci_Position position) {
	return accessor->SafeGetCharAt(position);
}

int notex_cpp_style(LexAccessor *accessor, Sci_Position position) {
	return accessor->StyleAt(position);
}

Sci_Position notex_cpp_line(LexAccessor *accessor, Sci_Position position) {
	return accessor->GetLine(position);
}

Sci_Position notex_cpp_line_start(LexAccessor *accessor, Sci_Position line) {
	return accessor->LineStart(line);
}

Sci_Position notex_cpp_length(LexAccessor *accessor) {
	return accessor->Length();
}

int notex_cpp_level(LexAccessor *accessor, Sci_Position line) {
	return accessor->LevelAt(line);
}

void notex_cpp_set_level(LexAccessor *accessor, Sci_Position line, int level) {
	accessor->SetLevel(line, level);
}

bool notex_cpp_match(LexAccessor *accessor, Sci_Position position, const char *text, size_t length) {
	return accessor->Match(position, std::string_view(text, length));
}
}

namespace {
class LexerCPP : public ILexer5 {
	bool caseSensitive;
	bool hasIdentifierOptions = false;
	OptionsCPP options;
	OptionSetCPP osCPP;
	WordList wordLists[6];
	SubStyles subStyles{ styleSubable, SubStylesFirst, SubStylesAvailable, inactiveFlag };
	std::string returnBuffer;
	void *lexer = notex_cpp_create();
public:
	explicit LexerCPP(bool sensitive) : caseSensitive(sensitive) {}
	virtual ~LexerCPP() { notex_cpp_release(lexer); }
	LexerCPP(const LexerCPP &) = delete;
	LexerCPP &operator=(const LexerCPP &) = delete;
	// ORIGINAL_ILexer5_METHODS
};

Sci_Position SCI_METHOD LexerCPP::PropertySet(const char *key, const char *val) {
	if (!osCPP.PropertySet(&options, key, val))
		return -1;
	const std::string_view name(key);
	if (name == "lexer.cpp.allow.dollars" || name == "lexer.cpp.allow.hashes")
		hasIdentifierOptions = true;
	return 0;
}

const char *SCI_METHOD LexerCPP::PropertyGet(const char *key) {
	return osCPP.PropertyGet(key);
}

Sci_Position SCI_METHOD LexerCPP::WordListSet(int n, const char *words) {
	if (n < 0 || n >= static_cast<int>(std::size(wordLists)) || !wordLists[n].Set(words))
		return -1;
	if (n == 4) {
		notex_cpp_clear_macros(lexer);
		for (int i = 0; i < wordLists[n].Length(); ++i) {
			const std::string_view definition(wordLists[n].WordAt(i));
			notex_cpp_add_macro(lexer, definition.data(), definition.size());
		}
	}
	return 0;
}

void SCI_METHOD LexerCPP::Lex(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	LexAccessor accessor(document);
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length < 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	const unsigned flags = (caseSensitive ? 1u : 0u) |
		(hasIdentifierOptions && options.identifiersAllowDollars ? 2u : 0u) |
		(hasIdentifierOptions && options.identifiersAllowHashes ? 4u : 0u) |
		(options.stylingWithinPreprocessor ? 8u : 0u) |
		(options.enablePreprocessor ? 16u : 0u) |
		(options.verbatimStringsAllowEscapes ? 32u : 0u) |
		(options.triplequotedStrings ? 64u : 0u) |
		(options.hashquotedStrings ? 128u : 0u) |
		(options.backQuotedStrings != BackQuotedString::None ? 256u : 0u) |
		(options.backQuotedStrings == BackQuotedString::TemplateLiteral ? 512u : 0u) |
		(options.escapeSequence ? 1024u : 0u) |
		(options.continuationOnlyStrings ? 2048u : 0u) |
		(options.identifiersAllowDollars ? 4096u : 0u) |
		(options.identifiersAllowHashes ? 8192u : 0u) |
		(wordLists[5].Length() ? 16384u : 0u) |
		(options.trackPreprocessor ? 32768u : 0u) |
		(options.updatePreprocessor ? 65536u : 0u);
	StyleContext context(start, length, initial, accessor);
	CppCursor cursor = SnapshotCpp(context);
	if (notex_cpp_lex(lexer, &accessor, &cursor, static_cast<Sci_Position>(start) + length, flags, this,
		[](const void *opaque, int list, const char *text, size_t size) -> int {
			const auto &owner = *static_cast<const LexerCPP *>(opaque);
			const std::string_view word(text, size);
			if (list == 6)
				return owner.subStyles.Classifier(SCE_C_IDENTIFIER).ValueFor(word);
			if (list == 7)
				return owner.subStyles.Classifier(SCE_C_COMMENTDOCKEYWORD).ValueFor(word);
			return owner.wordLists[list].InList(word);
		}))
		accessor.ChangeLexerState(start, start + length);
	notex_cpp_colour_to(&accessor, cursor.position, cursor.state);
	accessor.Flush();
}

void SCI_METHOD LexerCPP::Fold(Sci_PositionU start, Sci_Position length, int initial, IDocument *document) {
	if (!options.fold)
		return;
	LexAccessor accessor(document);
	const auto size = static_cast<Sci_PositionU>(accessor.Length());
	if (start > size || length <= 0 || static_cast<Sci_PositionU>(length) > size - start)
		return;
	const unsigned flags = (options.foldSyntaxBased ? 1u : 0u) |
		(options.foldComment && options.foldCommentMultiline ? 2u : 0u) |
		(options.foldComment && options.foldCommentExplicit ? 4u : 0u) |
		(options.foldExplicitAnywhere ? 8u : 0u) |
		(options.foldCompact ? 16u : 0u) |
		(options.foldAtElse ? 32u : 0u) |
		(options.foldPreprocessor ? 64u : 0u) |
		(options.foldPreprocessorAtElse ? 128u : 0u);
	const bool customMarkers = !options.foldExplicitStart.empty() && !options.foldExplicitEnd.empty();
	const CppFoldOptions foldOptions {flags,
		customMarkers ? options.foldExplicitStart.c_str() : nullptr,
		customMarkers ? options.foldExplicitEnd.c_str() : nullptr};
	notex_cpp_fold(&accessor, static_cast<Sci_Position>(start), static_cast<Sci_Position>(start) + length, initial, &foldOptions);
}
}

extern const LexerModule lmCPP(SCLEX_CPP, LexerCPP::LexerFactoryCPP, "cpp", cppWordLists);
extern const LexerModule lmCPPNoCase(SCLEX_CPPNOCASE, LexerCPP::LexerFactoryCPPInsensitive, "cppnocase", cppWordLists);
