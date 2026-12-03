// Native ABI and immutable metadata for the Rust GDScript lexer.
// Derived from LexGDScript.cxx. See ../../lexilla/License.txt.
// Scintilla source code edit control
/** @file LexGDScript.cxx
 ** Lexer for GDScript.
 **/
// Copyright 1998-2002 by Neil Hodgson <neilh@scintilla.org>
// Heavily modified later for GDScript
// The License.txt file describes the conditions under which this software may be distributed.

#include <cstdlib>
#include <cassert>
#include <cstring>

#include <string>
#include <string_view>
#include <vector>
#include <map>
#include <algorithm>
#include <functional>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"

#include "StringCopy.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "StyleContext.h"
#include "CharacterSet.h"
#include "CharacterCategory.h"
#include "LexerModule.h"
#include "OptionSet.h"
#include "SubStyles.h"
#include "DefaultLexer.h"

using namespace Scintilla;
using namespace Lexilla;

namespace {
// Options used for LexerGDScript
struct OptionsGDScript {
	int whingeLevel;
	bool base2or8Literals;
	bool stringsOverNewline;
	bool keywords2NoSubIdentifiers;
	bool fold;
	bool foldQuotes;
	bool foldCompact;
	bool unicodeIdentifiers;

	OptionsGDScript() noexcept {
		whingeLevel = 0;
		base2or8Literals = true;
		stringsOverNewline = false;
		keywords2NoSubIdentifiers = false;
		fold = false;
		foldQuotes = false;
		foldCompact = false;
		unicodeIdentifiers = true;
	}
};

const char *const gdscriptWordListDesc[] = {
	"Keywords",
	"Highlighted identifiers",
	nullptr
};

struct OptionSetGDScript : public OptionSet<OptionsGDScript> {
	OptionSetGDScript() {
		DefineProperty("lexer.gdscript.whinge.level", &OptionsGDScript::whingeLevel,
			       "For GDScript code, checks whether indenting is consistent. "
			       "The default, 0 turns off indentation checking, "
			       "1 checks whether each line is potentially inconsistent with the previous line, "
			       "2 checks whether any space characters occur before a tab character in the indentation, "
			       "3 checks whether any spaces are in the indentation, and "
			       "4 checks for any tab characters in the indentation. "
			       "1 is a good level to use.");

		DefineProperty("lexer.gdscript.literals.binary", &OptionsGDScript::base2or8Literals,
			       "Set to 0 to not recognise binary and octal literals: 0b1011 0o712.");

		DefineProperty("lexer.gdscript.strings.over.newline", &OptionsGDScript::stringsOverNewline,
			       "Set to 1 to allow strings to span newline characters.");

		DefineProperty("lexer.gdscript.keywords2.no.sub.identifiers", &OptionsGDScript::keywords2NoSubIdentifiers,
			       "When enabled, it will not style keywords2 items that are used as a sub-identifier. "
			       "Example: when set, will not highlight \"foo.open\" when \"open\" is a keywords2 item.");

		DefineProperty("fold", &OptionsGDScript::fold);

		DefineProperty("fold.gdscript.quotes", &OptionsGDScript::foldQuotes,
			       "This option enables folding multi-line quoted strings when using the GDScript lexer.");

		DefineProperty("fold.compact", &OptionsGDScript::foldCompact);

		DefineProperty("lexer.gdscript.unicode.identifiers", &OptionsGDScript::unicodeIdentifiers,
			       "Set to 0 to not recognise Unicode identifiers.");

		DefineWordListSets(gdscriptWordListDesc);
	}
};

const char styleSubable[] = { SCE_GD_IDENTIFIER, 0 };

LexicalClass lexicalClasses[] = {
	// Lexer GDScript SCLEX_GDSCRIPT SCE_GD_:
	0, "SCE_GD_DEFAULT", "default", "White space",
	1, "SCE_GD_COMMENTLINE", "comment line", "Comment",
	2, "SCE_GD_NUMBER", "literal numeric", "Number",
	3, "SCE_GD_STRING", "literal string", "String",
	4, "SCE_GD_CHARACTER", "literal string", "Single quoted string",
	5, "SCE_GD_WORD", "keyword", "Keyword",
	6, "SCE_GD_TRIPLE", "literal string", "Triple quotes",
	7, "SCE_GD_TRIPLEDOUBLE", "literal string", "Triple double quotes",
	8, "SCE_GD_CLASSNAME", "identifier", "Class name definition",
	9, "SCE_GD_FUNCNAME", "identifier", "Function or method name definition",
	10, "SCE_GD_OPERATOR", "operator", "Operators",
	11, "SCE_GD_IDENTIFIER", "identifier", "Identifiers",
	12, "SCE_GD_COMMENTBLOCK", "comment", "Comment-blocks",
	13, "SCE_GD_STRINGEOL", "error literal string", "End of line where string is not closed",
	14, "SCE_GD_WORD2", "identifier", "Highlighted identifiers",
	15, "SCE_GD_ANNOTATION", "annotation", "Annotations",
	16, "SCE_GD_NODEPATH", "path", "Node path",
};

}

class LexerGDScript : public DefaultLexer {
	WordList keywords;
	WordList keywords2;
	OptionsGDScript options;
	OptionSetGDScript osGDScript;
	enum { ssIdentifier };
	SubStyles subStyles{styleSubable};
public:
	explicit LexerGDScript() :
		DefaultLexer("gdscript", SCLEX_GDSCRIPT, lexicalClasses, ELEMENTS(lexicalClasses)) {
	}
	~LexerGDScript() override {
	}
	void SCI_METHOD Release() override {
		delete this;
	}
	int SCI_METHOD Version() const override {
		return lvRelease5;
	}
	const char *SCI_METHOD PropertyNames() override {
		return osGDScript.PropertyNames();
	}
	int SCI_METHOD PropertyType(const char *name) override {
		return osGDScript.PropertyType(name);
	}
	const char *SCI_METHOD DescribeProperty(const char *name) override {
		return osGDScript.DescribeProperty(name);
	}
	Sci_Position SCI_METHOD PropertySet(const char *key, const char *val) override;
	const char * SCI_METHOD PropertyGet(const char *key) override {
		return osGDScript.PropertyGet(key);
	}
	const char *SCI_METHOD DescribeWordListSets() override {
		return osGDScript.DescribeWordListSets();
	}
	Sci_Position SCI_METHOD WordListSet(int n, const char *wl) override;
	void SCI_METHOD Lex(Sci_PositionU startPos, Sci_Position length, int initStyle, IDocument *pAccess) override;
	void SCI_METHOD Fold(Sci_PositionU startPos, Sci_Position length, int initStyle, IDocument *pAccess) override;

	void *SCI_METHOD PrivateCall(int, void *) override {
		return nullptr;
	}

	int SCI_METHOD LineEndTypesSupported() override {
		return SC_LINE_END_TYPE_UNICODE;
	}

	int SCI_METHOD AllocateSubStyles(int styleBase, int numberStyles) override {
		return subStyles.Allocate(styleBase, numberStyles);
	}
	int SCI_METHOD SubStylesStart(int styleBase) override {
		return subStyles.Start(styleBase);
	}
	int SCI_METHOD SubStylesLength(int styleBase) override {
		return subStyles.Length(styleBase);
	}
	int SCI_METHOD StyleFromSubStyle(int subStyle) override {
		const int styleBase = subStyles.BaseStyle(subStyle);
		return styleBase;
	}
	int SCI_METHOD PrimaryStyleFromStyle(int style) override {
		return style;
	}
	void SCI_METHOD FreeSubStyles() override {
		subStyles.Free();
	}
	void SCI_METHOD SetIdentifiers(int style, const char *identifiers) override {
		subStyles.SetIdentifiers(style, identifiers);
	}
	int SCI_METHOD DistanceToSecondaryStyles() override {
		return 0;
	}
	const char *SCI_METHOD GetSubStyleBases() override {
		return styleSubable;
	}

	static ILexer5 *LexerFactoryGDScript() {
		return new LexerGDScript();
	}

};

Sci_Position SCI_METHOD LexerGDScript::PropertySet(const char *key, const char *val) {
	if (osGDScript.PropertySet(&options, key, val)) {
		return 0;
	}
	return -1;
}

Sci_Position SCI_METHOD LexerGDScript::WordListSet(int n, const char *wl) {
	WordList *wordListN = nullptr;
	switch (n) {
	case 0:
		wordListN = &keywords;
		break;
	case 1:
		wordListN = &keywords2;
		break;
	default:
		break;
	}
	Sci_Position firstModification = -1;
	if (wordListN) {
		WordList wlNew;
		wlNew.Set(wl);
		if (*wordListN != wlNew) {
			wordListN->Set(wl);
			firstModification = 0;
		}
	}
	return firstModification;
}



extern "C" {
void notex_gdscript_lex(Accessor *, WordList *[], const WordClassifier *, Sci_PositionU, Sci_PositionU, int, unsigned int, int);
void notex_gdscript_fold(Accessor *, Sci_PositionU, Sci_PositionU, unsigned int);
int notex_gdscript_substyle(const WordClassifier *classifier, const char *text, size_t length) {
    return classifier->ValueFor(std::string_view(text, length));
}
}
void SCI_METHOD LexerGDScript::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor source(document, nullptr);
    WordList *words[] = {&keywords, &keywords2};
    const unsigned int flags = (options.base2or8Literals ? 1u : 0u)
        | (options.stringsOverNewline ? 2u : 0u)
        | (options.keywords2NoSubIdentifiers ? 4u : 0u)
        | (options.unicodeIdentifiers ? 8u : 0u);
    notex_gdscript_lex(&source, words, &subStyles.Classifier(SCE_GD_IDENTIFIER), start, length, init, flags, options.whingeLevel);
}
void SCI_METHOD LexerGDScript::Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
    if (!options.fold) return;
    Accessor source(document, nullptr);
    notex_gdscript_fold(&source, start, length, (options.foldQuotes ? 1u : 0u) | (options.foldCompact ? 2u : 0u));
}
extern const LexerModule lmGDScript(SCLEX_GDSCRIPT, LexerGDScript::LexerFactoryGDScript, "gdscript", gdscriptWordListDesc);
