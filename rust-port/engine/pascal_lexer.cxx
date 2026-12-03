// Scintilla source code edit control
/** @file LexPascal.cxx
 ** Lexer for Pascal.
 ** Written by Laurent le Tynevez
 ** Updated by Simon Steele <s.steele@pnotepad.org> September 2002
 ** Updated by Mathias Rauen <scite@madshi.net> May 2003 (Delphi adjustments)
 ** Completely rewritten by Marko Njezic <sf@maxempire.com> October 2008
 **/

/*

A few words about features of the new completely rewritten LexPascal...

Generally speaking LexPascal tries to support all available Delphi features (up
to Delphi XE4 at this time).

~ HIGHLIGHTING:

If you enable "lexer.pascal.smart.highlighting" property, some keywords will
only be highlighted in appropriate context. As implemented those are keywords
related to property and DLL exports declarations (similar to how Delphi IDE
works).

For example, keywords "read" and "write" will only be highlighted if they are in
property declaration:

property MyProperty: boolean read FMyProperty write FMyProperty;

~ FOLDING:

Folding is supported in the following cases:

- Folding of stream-like comments
- Folding of groups of consecutive line comments
- Folding of preprocessor blocks (the following preprocessor blocks are
supported: IF / IFEND; IFDEF, IFNDEF, IFOPT / ENDIF and REGION / ENDREGION
blocks), including nesting of preprocessor blocks up to 255 levels
- Folding of code blocks on appropriate keywords (the following code blocks are
supported: "begin, asm, record, try, case / end" blocks, class & object
declarations and interface declarations)

Remarks:

- Folding of code blocks tries to handle all special cases in which folding
should not occur. As implemented those are:

1. Structure "record case / end" (there's only one "end" statement and "case" is
ignored as fold point)
2. Forward class declarations ("type TMyClass = class;") and object method
declarations ("TNotifyEvent = procedure(Sender: TObject) of object;") are
ignored as fold points
3. Simplified complete class declarations ("type TMyClass = class(TObject);")
are ignored as fold points
4. Every other situation when class keyword doesn't actually start class
declaration ("class procedure", "class function", "class of", "class var",
"class property" and "class operator")
5. Forward (disp)interface declarations ("type IMyInterface = interface;") are
ignored as fold points

- Folding of code blocks inside preprocessor blocks is disabled (any comments
inside them will be folded fine) because there is no guarantee that complete
code block will be contained inside folded preprocessor block in which case
folded code block could end prematurely at the end of preprocessor block if
there is no closing statement inside. This was done in order to properly process
document that may contain something like this:

type
{$IFDEF UNICODE}
  TMyClass = class(UnicodeAncestor)
{$ELSE}
  TMyClass = class(AnsiAncestor)
{$ENDIF}
  private
  ...
  public
  ...
  published
  ...
end;

If class declarations were folded, then the second class declaration would end
at "$ENDIF" statement, first class statement would end at "end;" statement and
preprocessor "$IFDEF" block would go all the way to the end of document.
However, having in mind all this, if you want to enable folding of code blocks
inside preprocessor blocks, you can disable folding of preprocessor blocks by
changing "fold.preprocessor" property, in which case everything inside them
would be folded.

~ KEYWORDS:

The list of keywords that can be used in pascal.properties file (up to Delphi
XE4):

- Keywords: absolute abstract and array as asm assembler automated begin case
cdecl class const constructor delayed deprecated destructor dispid dispinterface
div do downto dynamic else end except experimental export exports external far
file final finalization finally for forward function goto helper if
implementation in inherited initialization inline interface is label library
message mod near nil not object of on operator or out overload override packed
pascal platform private procedure program property protected public published
raise record reference register reintroduce repeat resourcestring safecall
sealed set shl shr static stdcall strict string then threadvar to try type unit
unsafe until uses var varargs virtual while winapi with xor

- Keywords related to the "smart highlithing" feature: add default implements
index name nodefault read readonly remove stored write writeonly

- Keywords related to Delphi packages (in addition to all above): package
contains requires

*/

#include <cstdlib>
#include <cassert>
#include <cstring>

#include <string>
#include <string_view>
#include <map>
#include <algorithm>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"

#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "CharacterSet.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "DefaultLexer.h"

using namespace Lexilla;

namespace {

// Options used for LexerPascal
struct OptionsPascal {
	bool bSmartHighlighting = true;
	bool fold = false;
	bool foldComment = false;
	bool foldPreprocessor = false;
	bool foldCompact = true;
};

const char *const pascalWordListDesc[] = {
	"Keywords",
	nullptr
};

struct OptionSetPascal : public OptionSet<OptionsPascal> {
	OptionSetPascal() {
		DefineProperty("lexer.pascal.smart.highlighting", &OptionsPascal::bSmartHighlighting,
			"Set to 0 to not completely handle some complex features like 'property'.");

		DefineProperty("fold", &OptionsPascal::fold);

		DefineProperty("fold.comment", &OptionsPascal::foldComment);

		DefineProperty("fold.preprocessor", &OptionsPascal::foldPreprocessor);

		DefineProperty("fold.compact", &OptionsPascal::foldCompact);

		DefineWordListSets(pascalWordListDesc);
	}
};

const LexicalClass lexicalClasses[] = {
	// Lexer pascal SCLEX_PASCAL SCE_PAS_
	0, "SCE_PAS_DEFAULT", "default", "White space",
	1, "SCE_PAS_IDENTIFIER", "identifier", "Identifier",
	2, "SCE_PAS_COMMENT", "comment", "Comment: { ... }",
	3, "SCE_PAS_COMMENT2", "comment", "Comment: (* ... *)",
	4, "SCE_PAS_COMMENTLINE","comment line", "Line Comment: // ...",
	5, "SCE_PAS_PREPROCESSOR", "preprocessor", "Preprocessor: {$ ... }",
	6, "SCE_PAS_PREPROCESSOR2", "preprocessor", "Preprocessor: (*$ ... *)",
	7, "SCE_PAS_NUMBER", "literal numeric", "Number",
	8, "SCE_PAS_HEXNUMBER", "literal numeric", "Hex Number",
	9, "SCE_PAS_WORD", "keyword", "Keyword",
	10, "SCE_PAS_STRING", "literal string", "Single quoted string",
	11, "SCE_PAS_STRINGEOL", "error literal string", "End of line where string is not closed",
	12, "SCE_PAS_CHARACTER","literal string character", "Character",
	13, "SCE_PAS_OPERATOR","operator", "Operator",
	14, "SCE_PAS_ASM", "assembler", "Inline Assembler", 
	15, "SCE_PAS_MULTILINESTRING", "literal string multiline", "Triple quoted multiline string",
};

class LexerPascal : public DefaultLexer {
	WordList keywords;
	OptionsPascal options;
	OptionSetPascal osPascal;
public:
	explicit LexerPascal() :
		DefaultLexer("pascal", SCLEX_PASCAL, lexicalClasses, std::size(lexicalClasses)) {
		SetOptionSet(&osPascal);
	}
	LexerPascal(const LexerPascal &) = delete;
	LexerPascal(LexerPascal &&) = delete;
	LexerPascal &operator=(const LexerPascal &) = delete;
	LexerPascal &operator=(LexerPascal &&) = delete;
	~LexerPascal() override = default;

	Sci_Position SCI_METHOD PropertySet(const char *key, const char *val) override;
	Sci_Position SCI_METHOD WordListSet(int n, const char *wl) override;
	void SCI_METHOD Lex(Sci_PositionU startPos, Sci_Position length, int initStyle, Scintilla::IDocument *pAccess) override;
	void SCI_METHOD Fold(Sci_PositionU startPos, Sci_Position length, int initStyle, Scintilla::IDocument *pAccess) override;

	static ILexer5 *LexerFactoryPascal() {
		return new LexerPascal();
	}
};

Sci_Position SCI_METHOD LexerPascal::PropertySet(const char *key, const char *val) {
	if (osPascal.PropertySet(&options, key, val)) {
		return 0;
	}
	return -1;
}

Sci_Position SCI_METHOD LexerPascal::WordListSet(int n, const char *wl) {
	WordList *wordListN = nullptr;
	switch (n) {
	case 0:
		wordListN = &keywords;
		break;
	default:
		break;
	}
	Sci_Position firstModification = -1;
	if (wordListN) {
		if (wordListN->Set(wl)) {
			firstModification = 0;
		}
	}
	return firstModification;
}


extern "C" void notex_pascal_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int, bool);
extern "C" void notex_pascal_fold(Accessor *, Sci_PositionU, Sci_PositionU, int, unsigned int);
void LexerPascal::Lex(Sci_PositionU start, Sci_Position length, int initial, Scintilla::IDocument *document) {
    Accessor styler(document, nullptr);
    WordList *words[] = {&keywords};
    notex_pascal_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial, options.bSmartHighlighting);
}
void LexerPascal::Fold(Sci_PositionU start, Sci_Position length, int initial, Scintilla::IDocument *document) {
    if (!options.fold) return;
    Accessor styler(document, nullptr);
    unsigned int flags = options.foldComment | (options.foldPreprocessor << 1) | (options.foldCompact << 2);
    notex_pascal_fold(&styler, start, static_cast<Sci_PositionU>(length), initial, flags);
}
}
extern const LexerModule lmPascal(SCLEX_PASCAL, LexerPascal::LexerFactoryPascal, "pascal", pascalWordListDesc);
