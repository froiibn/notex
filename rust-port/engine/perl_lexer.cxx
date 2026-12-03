// Perl native metadata and lexer ABI only. Algorithms are Rust.
// Scintilla source code edit control
/** @file LexPerl.cxx
 ** Lexer for Perl.
 ** Converted to lexer object by "Udo Lechner" <dlchnr(at)gmx(dot)net>
 **/
// Copyright 1998-2008 by Neil Hodgson <neilh@scintilla.org>
// Lexical analysis fixes by Kein-Hong Man <mkh@pl.jaring.my>
// The License.txt file describes the conditions under which this software may be distributed.

#include <cstdlib>
#include <cassert>
#include <cstring>
#include <cctype>
#include <cstdio>
#include <cstdarg>

#include <string>
#include <string_view>
#include <map>
#include <algorithm>
#include <functional>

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

using namespace Scintilla;
using namespace Lexilla;

struct OptionsPerl {
	bool fold;
	bool foldComment;
	bool foldCompact;
	// Custom folding of POD and packages
	bool foldPOD;            // fold.perl.pod
	// Enable folding Pod blocks when using the Perl lexer.
	bool foldPackage;        // fold.perl.package
	// Enable folding packages when using the Perl lexer.

	bool foldCommentExplicit;

	bool foldAtElse;

	OptionsPerl() {
		fold = false;
		foldComment = false;
		foldCompact = true;
		foldPOD = true;
		foldPackage = true;
		foldCommentExplicit = true;
		foldAtElse = false;
	}
};

const char *const perlWordListDesc[] = {
	"Keywords",
	nullptr
};

struct OptionSetPerl : public OptionSet<OptionsPerl> {
	OptionSetPerl() {
		DefineProperty("fold", &OptionsPerl::fold);

		DefineProperty("fold.comment", &OptionsPerl::foldComment);

		DefineProperty("fold.compact", &OptionsPerl::foldCompact);

		DefineProperty("fold.perl.pod", &OptionsPerl::foldPOD,
		        "Set to 0 to disable folding Pod blocks when using the Perl lexer.");

		DefineProperty("fold.perl.package", &OptionsPerl::foldPackage,
		        "Set to 0 to disable folding packages when using the Perl lexer.");

		DefineProperty("fold.perl.comment.explicit", &OptionsPerl::foldCommentExplicit,
		        "Set to 0 to disable explicit folding.");

		DefineProperty("fold.perl.at.else", &OptionsPerl::foldAtElse,
		               "This option enables Perl folding on a \"} else {\" line of an if statement.");

		DefineWordListSets(perlWordListDesc);
	}
};

const LexicalClass lexicalClasses[] = {
	// Lexer perl SCLEX_PERL SCE_PL_:
	0, "SCE_PL_DEFAULT", "default", "white space",
	1, "SCE_PL_ERROR", "error", "error",
	2, "SCE_PL_COMMENTLINE", "comment line", "comment",
	3, "SCE_PL_POD", "data", "pod: = at beginning of line",
	4, "SCE_PL_NUMBER", "literal numeric", "number",
	5, "SCE_PL_WORD", "keyword", "keyword",
	6, "SCE_PL_STRING", "literal string interpolated", "double quoted string",
	7, "SCE_PL_CHARACTER", "literal string", "single quoted string",
	8, "SCE_PL_PUNCTUATION", "operator", "symbols / punctuation. currently not used",
	9, "SCE_PL_PREPROCESSOR", "preprocessor unused", "preprocessor. currently not used",
	10, "SCE_PL_OPERATOR", "operator", "operators",
	11, "SCE_PL_IDENTIFIER", "identifier", "identifiers (functions, etc.)",
	12, "SCE_PL_SCALAR", "identifier", "scalars: $var",
	13, "SCE_PL_ARRAY", "identifier", "array: @var",
	14, "SCE_PL_HASH", "identifier", "hash: %var",
	15, "SCE_PL_SYMBOLTABLE", "identifier", "symbol table: *var",
	16, "SCE_PL_VARIABLE_INDEXER", "identifier unused", "sce_pl_variable_indexer allocated but unused",
	17, "SCE_PL_REGEX", "literal regex", "regex: /re/ or m{re}",
	18, "SCE_PL_REGSUBST", "literal regex", "substitution: s/re/ore/",
	19, "SCE_PL_LONGQUOTE", "literal string", "long quote (qq, qr, qw, qx) -- obsolete: replaced by qq, qx, qr, qw",
	20, "SCE_PL_BACKTICKS", "literal string interpolated", "back ticks",
	21, "SCE_PL_DATASECTION", "data", "data section: __data__ or __end__ at beginning of line",
	22, "SCE_PL_HERE_DELIM", "here-doc literal string", "here-doc (delimiter)",
	23, "SCE_PL_HERE_Q", "here-doc literal string", "here-doc (single quoted, q)",
	24, "SCE_PL_HERE_QQ", "here-doc literal string interpolated", "here-doc (double quoted, qq)",
	25, "SCE_PL_HERE_QX", "here-doc literal interpolated", "here-doc (back ticks, qx)",
	26, "SCE_PL_STRING_Q", "literal string", "single quoted string, generic",
	27, "SCE_PL_STRING_QQ", "literal string interpolated", "qq = double quoted string",
	28, "SCE_PL_STRING_QX", "literal string interpolated", "qx = back ticks",
	29, "SCE_PL_STRING_QR", "literal regex", "qr = regex",
	30, "SCE_PL_STRING_QW", "literal string interpolated", "qw = array",
	31, "SCE_PL_POD_VERB", "data", "pod: verbatim paragraphs",
	32, "", "predefined", "",
	33, "", "predefined", "",
	34, "", "predefined", "",
	35, "", "predefined", "",
	36, "", "predefined", "",
	37, "", "predefined", "",
	38, "", "predefined", "",
	39, "", "predefined", "",
	40, "SCE_PL_SUB_PROTOTYPE", "identifier", "subroutine prototype",
	41, "SCE_PL_FORMAT_IDENT", "identifier", "format identifier",
	42, "SCE_PL_FORMAT", "literal string", "format body",
	43, "SCE_PL_STRING_VAR", "identifier interpolated", "double quoted string (interpolated variable)",
	44, "SCE_PL_XLAT", "literal string", "translation: tr{}{} y{}{}",
	45, "", "unused", "",
	46, "", "unused", "",
	47, "", "unused", "",
	48, "", "unused", "",
	49, "", "unused", "",
	50, "", "unused", "",
	51, "", "unused", "",
	52, "", "unused", "",
	53, "", "unused", "",
	54, "SCE_PL_REGEX_VAR", "identifier interpolated", "regex: /re/ or m{re} (interpolated variable)",
	55, "SCE_PL_REGSUBST_VAR", "identifier interpolated", "substitution: s/re/ore/ (interpolated variable)",
	56, "", "unused", "",
	57, "SCE_PL_BACKTICKS_VAR", "identifier interpolated", "back ticks (interpolated variable)",
	58, "", "unused", "",
	59, "", "unused", "",
	60, "", "unused", "",
	61, "SCE_PL_HERE_QQ_VAR", "identifier interpolated", "here-doc (double quoted, qq) (interpolated variable)",
	62, "SCE_PL_HERE_QX_VAR", "identifier interpolated", "here-doc (back ticks, qx) (interpolated variable)",
	63, "", "unused", "",
	64, "SCE_PL_STRING_QQ_VAR", "identifier interpolated", "qq = double quoted string (interpolated variable)",
	65, "SCE_PL_STRING_QX_VAR", "identifier interpolated", "qx = back ticks (interpolated variable)",
	66, "SCE_PL_STRING_QR_VAR", "identifier interpolated", "qr = regex (interpolated variable)",
};

class LexerPerl : public DefaultLexer {
	WordList keywords;
	OptionsPerl options;
	OptionSetPerl osPerl;
public:
	LexerPerl() : DefaultLexer("perl", SCLEX_PERL, lexicalClasses, std::size(lexicalClasses)) {}
	~LexerPerl() override = default;
	void SCI_METHOD Release() override {
		delete this;
	}
	int SCI_METHOD Version() const override {
		return lvRelease5;
	}
	const char *SCI_METHOD PropertyNames() override {
		return osPerl.PropertyNames();
	}
	int SCI_METHOD PropertyType(const char *name) override {
		return osPerl.PropertyType(name);
	}
	const char *SCI_METHOD DescribeProperty(const char *name) override {
		return osPerl.DescribeProperty(name);
	}
	Sci_Position SCI_METHOD PropertySet(const char *key, const char *val) override;
	const char * SCI_METHOD PropertyGet(const char *key) override {
		return osPerl.PropertyGet(key);
	}
	const char *SCI_METHOD DescribeWordListSets() override {
		return osPerl.DescribeWordListSets();
	}
	Sci_Position SCI_METHOD WordListSet(int n, const char *wl) override;
	void SCI_METHOD Lex(Sci_PositionU startPos, Sci_Position length, int initStyle, IDocument *pAccess) override;
	void SCI_METHOD Fold(Sci_PositionU startPos, Sci_Position length, int initStyle, IDocument *pAccess) override;

	void *SCI_METHOD PrivateCall(int, void *) override {
		return nullptr;
	}

	static ILexer5 *LexerFactoryPerl() {
		return new LexerPerl();
	}
};

Sci_Position SCI_METHOD LexerPerl::PropertySet(const char *key, const char *val) {
	if (osPerl.PropertySet(&options, key, val)) {
		return 0;
	}
	return -1;
}

Sci_Position SCI_METHOD LexerPerl::WordListSet(int n, const char *wl) {
	WordList *wordListN = nullptr;
	switch (n) {
	case 0:
		wordListN = &keywords;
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


extern "C" void notex_perl_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_perl_fold(void *, size_t, size_t, unsigned);
void SCI_METHOD LexerPerl::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
 Accessor source(document, nullptr);const WordList *lists[]={&keywords};
 notex_perl_lex(&source,lists,start,length,init);
}
void SCI_METHOD LexerPerl::Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
 Accessor source(document, nullptr);
 const unsigned flags=unsigned(options.fold)|(unsigned(options.foldComment)<<1)|(unsigned(options.foldCompact)<<2)|
 (unsigned(options.foldPOD)<<3)|(unsigned(options.foldPackage)<<4)|(unsigned(options.foldCommentExplicit)<<5)|(unsigned(options.foldAtElse)<<6);
 notex_perl_fold(&source,start,length,flags);
}
extern const LexerModule lmPerl(SCLEX_PERL, LexerPerl::LexerFactoryPerl, "perl", perlWordListDesc);
