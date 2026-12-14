// Native differential tests for migrated Lexilla lexer catalogue entries.

#include <algorithm>
#include <atomic>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "Lexilla.h"
#include "LexerModule.h"
#include "TestDocument.h"
#include "UniConversion.h"
#include "notex_ported_lexer_references.h"

extern const Lexilla::LexerModule lmDiffOriginal;
extern const Lexilla::LexerModule lmMakeOriginal;
extern const Lexilla::LexerModule lmPropsOriginal;
extern const Lexilla::LexerModule lmYAMLOriginal;
extern const Lexilla::LexerModule lmJSONOriginal;
extern const Lexilla::LexerModule lmTOMLOriginal;
extern const Lexilla::LexerModule lmPowerShellOriginal;
extern const Lexilla::LexerModule lmRegistryOriginal;
extern const Lexilla::LexerModule lmCmakeOriginal;
extern const Lexilla::LexerModule lmForthOriginal;
extern const Lexilla::LexerModule lmROriginal;
extern const Lexilla::LexerModule lmBatchOriginal;
extern const Lexilla::LexerModule lmSmalltalkOriginal;
extern const Lexilla::LexerModule lmInnoOriginal;
extern const Lexilla::LexerModule lmKixOriginal;
extern const Lexilla::LexerModule lmNullOriginal;
extern const Lexilla::LexerModule lmIndentOriginal;
extern const Lexilla::LexerModule lmAsn1Original;
extern const Lexilla::LexerModule lmSorcOriginal;
extern const Lexilla::LexerModule lmMaximaOriginal;
extern const Lexilla::LexerModule lmConfOriginal;
extern const Lexilla::LexerModule lmRustOriginal;
extern const Lexilla::LexerModule lmPOOriginal;
extern const Lexilla::LexerModule lmSpiceOriginal;
extern const Lexilla::LexerModule lmNncrontabOriginal;
extern const Lexilla::LexerModule lmLotOriginal;
extern const Lexilla::LexerModule lmMMIXALOriginal;
extern const Lexilla::LexerModule lmCsoundOriginal;
extern const Lexilla::LexerModule lmESCRIPTOriginal;
extern const Lexilla::LexerModule lmPLMOriginal;
extern const Lexilla::LexerModule lmLoutOriginal;
extern const Lexilla::LexerModule lmLISPOriginal;
extern const Lexilla::LexerModule lmEiffelOriginal;
extern const Lexilla::LexerModule lmEiffelkwOriginal;
extern const Lexilla::LexerModule lmBibTeXOriginal;
extern const Lexilla::LexerModule lmBullantOriginal;
extern const Lexilla::LexerModule lmStataOriginal;
extern const Lexilla::LexerModule lmAVEOriginal;
extern const Lexilla::LexerModule lmGAPOriginal;
extern const Lexilla::LexerModule lmASYOriginal;
extern const Lexilla::LexerModule lmAPDLOriginal;
extern const Lexilla::LexerModule lmSASOriginal;
extern const Lexilla::LexerModule lmAVSOriginal;
extern const Lexilla::LexerModule lmGui4CliOriginal;
extern const Lexilla::LexerModule lmDMISOriginal;
extern const Lexilla::LexerModule lmSpecmanOriginal;
extern const Lexilla::LexerModule lmDMAPOriginal;
extern const Lexilla::LexerModule lmPOVOriginal;
extern const Lexilla::LexerModule lmOpalOriginal;
extern const Lexilla::LexerModule lmSMLOriginal;
extern const Lexilla::LexerModule lmCamlOriginal;
extern const Lexilla::LexerModule lmEDIFACTOriginal;
extern const Lexilla::LexerModule lmSINEXOriginal;
extern const Lexilla::LexerModule lmMETAPOSTOriginal;
extern const Lexilla::LexerModule lmTALOriginal;
extern const Lexilla::LexerModule lmTACLOriginal;
extern const Lexilla::LexerModule lmSTTXTOriginal;
extern const Lexilla::LexerModule lmVBOriginal;
extern const Lexilla::LexerModule lmVBScriptOriginal;
extern const Lexilla::LexerModule lmCILOriginal;
extern const Lexilla::LexerModule lmFlagShipOriginal;
extern const Lexilla::LexerModule lmTCLOriginal;
extern const Lexilla::LexerModule lmA68kOriginal;
extern const Lexilla::LexerModule lmPSOriginal;
extern const Lexilla::LexerModule lmX12Original;
extern const Lexilla::LexerModule lmScriptolOriginal;
extern const Lexilla::LexerModule lmAdaOriginal;
extern const Lexilla::LexerModule lmMSSQLOriginal;
extern const Lexilla::LexerModule lmREBOLOriginal;
extern const Lexilla::LexerModule lmSearchResultOriginal;
extern const Lexilla::LexerModule lmCPPOriginal;
extern const Lexilla::LexerModule lmCPPNoCaseOriginal;
extern const Lexilla::LexerModule lmHTMLOriginal;
extern const Lexilla::LexerModule lmXMLOriginal;
extern const Lexilla::LexerModule lmPHPSCRIPTOriginal;
extern const Lexilla::LexerModule lmPythonOriginal;

namespace {

enum class Lexer { Diff, Make, Props, Yaml, Json, Toml, PowerShell, Registry, Cmake, Forth, R, Batch, Smalltalk, Inno, Kix, Null, Indent, Asn1, Sorcus, Maxima, Conf, Rust, Po, Spice, Crontab, Lot, Mmixal, Csound, EScript, Plm, Lout, Lisp, Eiffel, EiffelKeywords, BibTex, Bullant, Stata, Ave, Gap, Asy, Apdl, Sas, Avs, Gui4Cli, Dmis, Specman, Dmap, Pov, Opal, Sml, Sinex, Caml, Metapost, Rebol, Tal, Tacl, Sttxt, Vb, VbScript, Mssql, Cil, Ada, Scriptol, X12, Flagship, Tcl, A68k, Ps, Cpp, CppNoCase, Html, Xml, PhpScript, Python };
enum class Mode { Whole, Lines, Partial, Edited };

struct ReleaseLexer {
	void operator()(Scintilla::ILexer5 *lexer) const {
		lexer->Release();
	}
};

using LexerPtr = std::unique_ptr<Scintilla::ILexer5, ReleaseLexer>;

const Lexilla::LexerModule &Reference(Lexer id) {
	switch (id) {
	case Lexer::Diff: return lmDiffOriginal;
	case Lexer::Make: return lmMakeOriginal;
	case Lexer::Props: return lmPropsOriginal;
	case Lexer::Yaml: return lmYAMLOriginal;
	case Lexer::Json: return lmJSONOriginal;
	case Lexer::Toml: return lmTOMLOriginal;
	case Lexer::PowerShell: return lmPowerShellOriginal;
	case Lexer::Registry: return lmRegistryOriginal;
	case Lexer::Cmake: return lmCmakeOriginal;
	case Lexer::Forth: return lmForthOriginal;
	case Lexer::R: return lmROriginal;
	case Lexer::Batch: return lmBatchOriginal;
	case Lexer::Smalltalk: return lmSmalltalkOriginal;
	case Lexer::Inno: return lmInnoOriginal;
	case Lexer::Kix: return lmKixOriginal;
	case Lexer::Null: return lmNullOriginal;
	case Lexer::Indent: return lmIndentOriginal;
	case Lexer::Asn1: return lmAsn1Original;
	case Lexer::Sorcus: return lmSorcOriginal;
	case Lexer::Maxima: return lmMaximaOriginal;
	case Lexer::Conf: return lmConfOriginal;
	case Lexer::Rust: return lmRustOriginal;
	case Lexer::Po: return lmPOOriginal;
	case Lexer::Spice: return lmSpiceOriginal;
	case Lexer::Crontab: return lmNncrontabOriginal;
	case Lexer::Lot: return lmLotOriginal;
	case Lexer::Mmixal: return lmMMIXALOriginal;
	case Lexer::Csound: return lmCsoundOriginal;
	case Lexer::EScript: return lmESCRIPTOriginal;
	case Lexer::Plm: return lmPLMOriginal;
	case Lexer::Lout: return lmLoutOriginal;
	case Lexer::Lisp: return lmLISPOriginal;
	case Lexer::Eiffel: return lmEiffelOriginal;
	case Lexer::EiffelKeywords: return lmEiffelkwOriginal;
	case Lexer::BibTex: return lmBibTeXOriginal;
	case Lexer::Bullant: return lmBullantOriginal;
	case Lexer::Stata: return lmStataOriginal;
	case Lexer::Ave: return lmAVEOriginal;
	case Lexer::Gap: return lmGAPOriginal;
	case Lexer::Asy: return lmASYOriginal;
	case Lexer::Apdl: return lmAPDLOriginal;
	case Lexer::Sas: return lmSASOriginal;
	case Lexer::Avs: return lmAVSOriginal;
	case Lexer::Gui4Cli: return lmGui4CliOriginal;
	case Lexer::Dmis: return lmDMISOriginal;
	case Lexer::Specman: return lmSpecmanOriginal;
	case Lexer::Dmap: return lmDMAPOriginal;
	case Lexer::Pov: return lmPOVOriginal;
	case Lexer::Opal: return lmOpalOriginal;
	case Lexer::Sml: return lmSMLOriginal;
	case Lexer::Caml: return lmCamlOriginal;
	case Lexer::Sinex: return lmSINEXOriginal;
	case Lexer::Metapost: return lmMETAPOSTOriginal;
	case Lexer::Rebol: return lmREBOLOriginal;
	case Lexer::Tal: return lmTALOriginal;
	case Lexer::Tacl: return lmTACLOriginal;
	case Lexer::Sttxt: return lmSTTXTOriginal;
	case Lexer::Vb: return lmVBOriginal;
	case Lexer::VbScript: return lmVBScriptOriginal;
	case Lexer::Mssql: return lmMSSQLOriginal;
	case Lexer::Cil: return lmCILOriginal;
	case Lexer::Scriptol: return lmScriptolOriginal;
	case Lexer::X12: return lmX12Original;
	case Lexer::Flagship: return lmFlagShipOriginal;
	case Lexer::Tcl: return lmTCLOriginal;
	case Lexer::A68k: return lmA68kOriginal;
	case Lexer::Ps: return lmPSOriginal;
	case Lexer::Ada: return lmAdaOriginal;
	case Lexer::Cpp: return lmCPPOriginal;
	case Lexer::CppNoCase: return lmCPPNoCaseOriginal;
	case Lexer::Html: return lmHTMLOriginal;
	case Lexer::Xml: return lmXMLOriginal;
	case Lexer::PhpScript: return lmPHPSCRIPTOriginal;
	case Lexer::Python: return lmPythonOriginal;
	}
	throw std::invalid_argument("Unknown lexer ID");
}

// The vendored TestDocument indexes LF/CRLF only and assumes valid UTF-8 in
// GetCharacterAndWidth. StyleContext needs the editor's CR and invalid-byte
// behavior too, including a width of one for an invalid sequence.
class FixtureDocument : public TestDocument {
	std::string_view bytes;
	std::vector<Sci_Position> starts;
	std::vector<Sci_Position> ends;
	std::vector<int> levels;
	std::vector<int> states;
	std::vector<int> indicatorValues;
	std::vector<std::pair<Sci_Position, Sci_Position>> lexerChanges;
public:
	explicit FixtureDocument(std::string_view text, bool followingFold = false) : bytes(text) {
		Set(text);
		starts.push_back(0);
		for (size_t i = 0; i < text.size(); ++i) {
			if (text[i] == '\n' || (text[i] == '\r' && (i + 1 == text.size() || text[i + 1] != '\n'))) {
				ends.push_back(text[i] == '\n' && i > 0 && text[i - 1] == '\r' ? i - 1 : i);
				starts.push_back(i + 1);
			}
		}
		ends.push_back(text.size());
		levels.assign(starts.size() + followingFold, SC_FOLDLEVELBASE);
		states.assign(starts.size(), 0);
	}

	Sci_Position LastLine() const noexcept {
		return static_cast<Sci_Position>(starts.size()) - 1;
	}

	Sci_Position SCI_METHOD LineFromPosition(Sci_Position position) const override {
		const auto found = std::upper_bound(starts.begin(), starts.end(), std::max<Sci_Position>(0, position));
		return found - starts.begin() - 1;
	}

	Sci_Position SCI_METHOD LineStart(Sci_Position line) const override {
		return line < 0 ? 0 : line > LastLine() ? Length() : starts.at(line);
	}

	Sci_Position SCI_METHOD LineEnd(Sci_Position line) const override {
		return line < 0 ? 0 : line > LastLine() ? Length() : ends.at(line);
	}
	char SCI_METHOD StyleAt(Sci_Position position) const override {
		return position >= 0 && position < Length() ? TestDocument::StyleAt(position) : 0;
	}

	int SCI_METHOD GetCharacterAndWidth(Sci_Position position, Sci_Position *width) const override {
		using namespace Scintilla::Internal;
		if (width)
			*width = 1;
		if (position < 0 || position >= Length())
			return 0;
		const auto remaining = bytes.substr(position);
		const auto lead = static_cast<unsigned char>(remaining[0]);
		if (UTF8IsAscii(lead))
			return lead;
		const int classification = UTF8Classify(remaining);
		if (classification & UTF8MaskInvalid)
			return 0xdc80 + lead;
		if (width)
			*width = classification & UTF8MaskWidth;
		return UnicodeFromUTF8(reinterpret_cast<const unsigned char *>(remaining.data()));
	}

	int SCI_METHOD GetLevel(Sci_Position line) const override {
		return ValidFoldLine(line) ? levels[line] : SC_FOLDLEVELBASE;
	}

	int SCI_METHOD SetLevel(Sci_Position line, int level) override {
		if (!ValidFoldLine(line))
			return level;
		const int previous = levels[line];
		levels[line] = level;
		return previous;
	}

	int SCI_METHOD GetLineState(Sci_Position line) const override {
		return ValidLine(line) ? states[line] : 0;
	}

	int SCI_METHOD SetLineState(Sci_Position line, int state) override {
		if (!ValidLine(line))
			return state;
		const int previous = states[line];
		states[line] = state;
		return previous;
	}

	void SCI_METHOD ChangeLexerState(Sci_Position start, Sci_Position end) override {
		lexerChanges.emplace_back(start, end);
	}

	const auto &LexerChanges() const noexcept {
		return lexerChanges;
	}

	void SCI_METHOD DecorationFillRange(Sci_Position position, int value, Sci_Position length) override {
		if (position < 0 || position > Length() || length <= 0)
			return;
		if (indicatorValues.empty())
			indicatorValues.assign(static_cast<size_t>(Length()), 0);
		const auto count = std::min(length, Length() - position);
		std::fill_n(indicatorValues.begin() + position, count, value);
	}

	int IndicatorAt(Sci_Position position) const noexcept {
		return indicatorValues.empty() ? 0 : indicatorValues[position];
	}

private:
	bool ValidFoldLine(Sci_Position line) const noexcept {
		return line >= 0 && static_cast<size_t>(line) < levels.size();
	}

	bool ValidLine(Sci_Position line) const noexcept {
		return line >= 0 && line <= LastLine();
	}
};

struct InjectedDocumentError : public std::exception {};

class ThrowingDocument final : public FixtureDocument {
	bool throwOnAdvance;

public:
	explicit ThrowingDocument(std::string_view text, bool throwOnAdvance_ = false) :
		FixtureDocument(text), throwOnAdvance(throwOnAdvance_) {}

	void SCI_METHOD GetCharRange(char *buffer, Sci_Position position, Sci_Position length) const override {
		if (!throwOnAdvance)
			throw InjectedDocumentError();
		FixtureDocument::GetCharRange(buffer, position, length);
	}

	int SCI_METHOD GetCharacterAndWidth(Sci_Position position, Sci_Position *width) const override {
		// The cursor constructor reads through offset 1 before entering Rust.
		if (throwOnAdvance && position == 2)
			throw InjectedDocumentError();
		return FixtureDocument::GetCharacterAndWidth(position, width);
	}
};

bool SameText(const char *first, const char *second) {
	if (!first || !second)
		return first == second;
	return std::string_view(first) == second;
}

bool SameMetadata(Scintilla::ILexer5 &first, Scintilla::ILexer5 &second) {
	if (first.Version() != second.Version() ||
	    first.GetIdentifier() != second.GetIdentifier() ||
	    first.LineEndTypesSupported() != second.LineEndTypesSupported() ||
	    first.NamedStyles() != second.NamedStyles() ||
	    !SameText(first.GetName(), second.GetName()) ||
	    !SameText(first.PropertyNames(), second.PropertyNames()) ||
	    !SameText(first.DescribeWordListSets(), second.DescribeWordListSets()) ||
	    !SameText(first.GetSubStyleBases(), second.GetSubStyleBases()))
		return false;

	for (int i = 0; i < first.NamedStyles(); ++i) {
		if (!SameText(first.NameOfStyle(i), second.NameOfStyle(i)) ||
		    !SameText(first.TagsOfStyle(i), second.TagsOfStyle(i)) ||
		    !SameText(first.DescriptionOfStyle(i), second.DescriptionOfStyle(i)))
			return false;
	}
	return true;
}

bool Configure(Scintilla::ILexer5 &first, Scintilla::ILexer5 &second, Lexer id, int options) {
	const auto property = [&first, &second](const char *name, const char *value) {
		return first.PropertySet(name, value) == second.PropertySet(name, value) &&
		       first.PropertyType(name) == second.PropertyType(name) &&
		       SameText(first.PropertyGet(name), second.PropertyGet(name)) &&
		       SameText(first.DescribeProperty(name), second.DescribeProperty(name));
	};
	if (id == Lexer::Make || id == Lexer::Yaml || id == Lexer::Toml) {
		const char *makeWords[] = {"", "ifdef ^inc", "^if include", "ifdef"};
		const char *yamlWords[] = {"", "true false yes no null ~", "TRUE False ^tr", "true false yes no"};
		const char *tomlWords[] = {"", "false inf nan true", "false ^tr", "false inf nan true"};
		const auto words = id == Lexer::Make ? makeWords : id == Lexer::Yaml ? yamlWords : tomlWords;
		for (const char *set : {words[1], words[2], words[0], words[options & 3], words[options & 3]}) {
			// LexerBase accepts only nonnegative indices by contract.
			for (int slot : {64, 1, 0}) {
				if (first.WordListSet(slot, set) != second.WordListSet(slot, set))
					return false;
			}
		}
	}
	if (!property("fold", options & 4 ? "0" : "1"))
		return false;
	if (id == Lexer::Cpp || id == Lexer::CppNoCase) {
		const char *const words[] = {
			"class in int let return static uuid var", "charCodeAt second stringify Upper",
			"file", "global JSON", "HAVE_COLOUR FEATURE=2 VERSION(a,b)=a+b", "TODO"
		};
		for (int slot = 0; slot < 6; ++slot) {
			if (first.WordListSet(slot, words[slot]) != second.WordListSet(slot, words[slot]))
				return false;
		}
		for (const auto base : {SCE_C_IDENTIFIER, SCE_C_COMMENTDOCKEYWORD}) {
			const int oldStyle = first.AllocateSubStyles(base, 1);
			const int newStyle = second.AllocateSubStyles(base, 1);
			if (oldStyle != newStyle || oldStyle < 0)
				return false;
			const char *identifiers = base == SCE_C_IDENTIFIER ? "map string vector" : "module";
			first.SetIdentifiers(oldStyle, identifiers);
			second.SetIdentifiers(newStyle, identifiers);
		}
		return property("fold.comment", options & 1 ? "1" : "0")
			&& property("fold.preprocessor", options & 2 ? "1" : "0")
			&& property("fold.cpp.preprocessor.at.else", options & 8 ? "1" : "0")
			&& property("fold.at.else", options & 8 ? "1" : "0")
			&& property("fold.cpp.explicit.start", options & 16 ? "OPEN" : "")
			&& property("fold.cpp.explicit.end", options & 16 ? "CLOSE" : "")
			&& property("fold.cpp.explicit.anywhere", options & 16 ? "1" : "0")
			&& property("lexer.cpp.escape.sequence", "1")
			&& property("lexer.cpp.enable.preprocessor", options & 32 ? "0" : "1")
			&& property("lexer.cpp.track.preprocessor", options & 64 ? "0" : "1")
			&& property("lexer.cpp.update.preprocessor", options & 128 ? "0" : "1")
			&& property("styling.within.preprocessor", options & 256 ? "1" : "0");
	}
	if (id == Lexer::Html || id == Lexer::Xml || id == Lexer::PhpScript) {
		const char *const words[] = {
			"b br body content div encoding head href html img language li link meta name p rel runat script src strong title type ul version xml xmlns",
			"const function var", "dim sub", "import pass", "echo __file__ __line__", "DOCTYPE ELEMENT ENTITY NOTATION"
		};
		for (int slot = 0; slot < 6; ++slot) {
			if (first.WordListSet(slot, words[slot]) != second.WordListSet(slot, words[slot]))
				return false;
		}
		const int bases[] = {SCE_H_TAG, SCE_H_ATTRIBUTE, SCE_HJ_WORD, SCE_HJA_WORD, SCE_HB_IDENTIFIER, SCE_HP_IDENTIFIER, SCE_HPHP_WORD};
		const char *const identifiers[] = {"destination", "from", "let", "serve", "PEEK", "parse", "decrypt nl2br"};
		for (int index = 0; index < 7; ++index) {
			const int oldStyle = first.AllocateSubStyles(bases[index], 1);
			const int newStyle = second.AllocateSubStyles(bases[index], 1);
			if (oldStyle != newStyle)
				return false;
			if (oldStyle >= 0) {
				first.SetIdentifiers(oldStyle, identifiers[index]);
				second.SetIdentifiers(newStyle, identifiers[index]);
			}
		}
		return property("fold.html", "1")
			&& property("fold.html.preprocessor", "1")
			&& property("fold.hypertext.comment", options & 1 ? "1" : "0")
			&& property("lexer.html.mako", options & 8 ? "1" : "0")
			&& property("lexer.html.django", options & 16 ? "1" : "0")
			&& property("lexer.xml.allow.scripts", options & 32 ? "0" : "1")
			&& property("lexer.xml.allow.php", options & 64 ? "0" : "2")
			&& property("lexer.xml.allow.asp", options & 128 ? "0" : "1")
			&& property("fold.xml.at.tag.open", options & 256 ? "1" : "0");
	}
	if (id == Lexer::Python) {
		const char *const keywords = "case class def else for if import in match pass print return while with yield";
		const int oldStyle = first.AllocateSubStyles(SCE_P_IDENTIFIER, 1);
		const int newStyle = second.AllocateSubStyles(SCE_P_IDENTIFIER, 1);
		if (oldStyle != newStyle || oldStyle < 0)
			return false;
		first.SetIdentifiers(oldStyle, "additional classified");
		second.SetIdentifiers(newStyle, "additional classified");
		return first.WordListSet(0, keywords) == second.WordListSet(0, keywords)
			&& first.WordListSet(1, "hilight") == second.WordListSet(1, "hilight")
			&& property("fold.compact", "1")
			&& property("fold.quotes.python", options & 1 ? "1" : "0")
			&& property("tab.timmy.whinge.level", options & 16 ? "4" : "0")
			&& property("lexer.python.strings.f.pep.701", options & 8 ? "1" : "0");
	}
	if (id == Lexer::Po)
		return property("fold.comment", options & 1 ? "1" : "0") &&
		       property("fold.compact", options & 2 ? "1" : "0");
	if (id == Lexer::Lot)
		return property("fold.compact", options & 1 ? "1" : "0");
	if (id == Lexer::Ada) {
		const char *words = options & 1 ? "procedure is begin null end goto all" : "";
		return first.WordListSet(0, words) == second.WordListSet(0, words);
	}
	if (id == Lexer::X12)
		return property("fold", options & 1 ? "1" : "0");
	if (id == Lexer::Ps) {
		const char *lists[] = {"moveto dup add level1", "show save level2", "exch level3", "rip", "user"};
		const char *levels[] = {"0", "1", "2", "3"};
		for (int slot = 0; slot < 5; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.compact", options & 1 ? "1" : "0")
			&& property("fold.at.else", options & 2 ? "1" : "0")
			&& property("ps.level", levels[(options >> 3) & 3]);
	}
	if (id == Lexer::A68k) {
		const char *lists[] = {"add move.l trap", "a0 d0 d1", "dc.b include macro endm",
			"ext add", "TODO FIXME", "\\brief \\param"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Tcl) {
		const char *lists[] = {"proc set socket vwait puts expr", "label", "class", "bind",
			"expand", "user1 -flag", "user2", "user3", "user4"};
		for (int slot = 0; slot < 9; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.comment", options & 1 ? "1" : "0")
			&& property("fold.compact", options & 2 ? "1" : "0");
	}
	if (id == Lexer::Flagship) {
		const char *lists[] = {"local if int char method", "printf write", "procedure return exit", "class", "param return"};
		for (int slot = 0; slot < 5; ++slot) {
			const char *words = slot == 4 && !(options & 2) ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("lexer.flagship.styling.within.preprocessor", options & 1 ? "1" : "0");
	}
	if (id == Lexer::Scriptol) {
		const char *words = options & 1 ? "class print if while return" : "";
		return first.WordListSet(0, words) == second.WordListSet(0, words);
	}
	if (id == Lexer::Cil) {
		const char *lists[] = {"public static void cil managed int32 string", ".method .assembly .locals",
			"ldstr ldarg.0 call ret init"};
		for (int slot = 0; slot < 3; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold", options & 1 ? "1" : "0")
			&& property("fold.comment", options & 2 ? "1" : "0")
			&& property("fold.cil.comment.multiline", options & 4 ? "1" : "0")
			&& property("fold.compact", options & 8 ? "1" : "0");
	}
	if (id == Lexer::Mssql) {
		const char *lists[] = {"select from as begin end case else when then declare create table exec", "int nvarchar case",
			"sysobjects dbo.sysobjects", "rowcount", "rowcount count", "sp_help", "or and is null like"};
		for (int slot = 0; slot < 7; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.comment", options & 1 ? "1" : "0")
			&& property("fold", options & 2 ? "1" : "0")
			&& property("fold.compact", options & 4 ? "1" : "0");
	}
	if (id == Lexer::Vb || id == Lexer::VbScript) {
		const char *lists[] = {"as dim or string put close", "key2", "key3", "key4"};
		for (int slot = 0; slot < 4; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold", options & 1 ? "1" : "0")
			&& property("lexer.vb.strings.multiline", options & 2 ? "1" : "0");
	}
	if (id == Lexer::Sttxt) {
		const char *lists[] = {"function_block var_input end_var if then end_if end_function_block",
			"int real", "sin", "fb1", "local", "pragma"};
		for (int slot = 0; slot < 6; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.comment", options & 1 ? "1" : "0")
			&& property("fold.preprocessor", options & 2 ? "1" : "0")
			&& property("fold.compact", options & 4 ? "1" : "0");
	}
	if (id == Lexer::Tal || id == Lexer::Tacl) {
		const char *lists[] = {"begin block end asm builtin", "move label", "nonreserved command"};
		for (int slot = 0; slot < 3; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.comment", options & 1 ? "1" : "0")
			&& property("fold.preprocessor", options & 2 ? "1" : "0")
			&& property("fold.compact", options & 4 ? "1" : "0");
	}
	if (id == Lexer::Rebol) {
		const char *lists[] = {"print form comment", "f2", "f3", "f4", "f5", "f6", "f7", "f8"};
		for (int slot = 0; slot < 8; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (options & 2 && slot == 7)
				words = "f8 print";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Metapost) {
		const char *lists[] = {"draw fill beginfig endfig def enddef known if fi", "textext scaled", "xyz_foo",
			"beginfig def if", "endfig enddef fi"};
		for (int slot = 0; slot < 5; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		const char *interfaces[] = {"0", "1", "2", "3"};
		return property("fold.compact", options & 1 ? "1" : "0")
			&& property("lexer.metapost.comment.process", options & 2 ? "1" : "0")
			&& property("lexer.metapost.interface.default", interfaces[(options >> 2) & 3]);
	}
	if (id == Lexer::Sinex)
		return property("fold.comment", options & 1 ? "1" : "0");
	if (id == Lexer::Sml || id == Lexer::Caml) {
		const auto primary = id == Lexer::Caml && (options & 4) ? "andalso val datatype fn let" : "val datatype fn let";
		const char *lists[] = {primary, "int", "map"};
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("lexer.caml.magic", options & 2 ? "1" : "0");
	}
	if (id == Lexer::Opal) {
		const char *lists[] = {"FUN DEF IF THEN ELSE FI", "Bool Nat String"};
		for (int slot = 0; slot < 2; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Pov) {
		const char *lists[] = {"declare include if end", "sphere box union", "texture pigment",
			"clock pi", "sin cos", "First", "Second", "Third"};
		for (int slot = 0; slot < 8; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.comment", options & 2 ? "1" : "0") &&
			property("fold.compact", options & 4 ? "0" : "1") &&
			property("fold.directive", options & 8 ? "1" : "0");
	}
	if (id == Lexer::Dmap) {
		const char *lists[] = {"if then else endif do while enddo", "sqrt abs", "custom matrix"};
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Specman) {
		const char *lists[] = {"struct if else extend", "keep uint", "sequence body", "Custom"};
		for (int slot = 0; slot < 4; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.comment", options & 2 ? "1" : "0") &&
			property("fold.compact", options & 4 ? "0" : "1") &&
			property("fold.at.else", options & 8 ? "1" : "0");
	}
	if (id == Lexer::Dmis) {
		const char *lists[] = {"IF ENDIF DO ENDDO FEAT", "POINT CART", "UNSUPPORTED", "EXPERIMENTAL", "IF DO", "ENDIF ENDDO"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Gui4Cli) {
		const char *lists[] = {"GLOBAL", "XONLOAD XBUTTON", "TEXT LABEL", "IF WHILE ENDIF", "SAY OPEN SHOW"};
		for (int slot = 0; slot < 5; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Avs) {
		const char *lists[] = {"function return global", "trim crop", "ffvideosource", "string eval", "width height", "custom"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.comment", options & 2 ? "1" : "0") &&
			property("fold.compact", options & 4 ? "0" : "1");
	}
	if (id == Lexer::Sas) {
		const char *lists[] = {"%macro %mend", "data proc run %do %end", "%substr %eval", "select output put set"};
		for (int slot = 0; slot < 4; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1") &&
			property("fold.at.else", options & 4 ? "1" : "0");
	}
	if (id == Lexer::Apdl) {
		const char *lists[] = {"/prep7", "finish n et", "/title", "*if *do *endif *enddo", "all", "sqrt abs"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Asy) {
		const char *lists[] = {"draw pair label if else", "currentpicture import drawline"};
		for (int slot = 0; slot < 2; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.comment", options & 2 ? "1" : "0") &&
			property("fold.compact", options & 4 ? "0" : "1") &&
			property("fold.at.else", options & 8 ? "1" : "0");
	}
	if (id == Lexer::Gap) {
		const char *lists[] = {"function if fi do od repeat until end", "Print Group", "local return", "true fail"};
		for (int slot = 0; slot < 4; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Ave) {
		const char *lists[] = {"if then for while end elseif", "av", "project", "list", "view", "thetheme"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Stata) {
		const char *lists[] = {"regress program display if else end", "double float byte str10"};
		for (int slot = 0; slot < 2; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1") &&
		       property("fold.at.else", options & 1 ? "1" : "0");
	}
	if (id == Lexer::Bullant) {
		const char *words = options & 1 ? "method case class debug test if lock transaction trap until while end" : "";
		return first.WordListSet(0, words) == second.WordListSet(0, words);
	}
	if (id == Lexer::BibTex) {
		const char *words = options & 1 ? "article book inproceedings misc string techreport" : "";
		return first.WordListSet(0, words) == second.WordListSet(0, words) &&
		       property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Eiffel || id == Lexer::EiffelKeywords) {
		const char *words = options & 1 ? "class deferred do end from if then once check inspect feature debug" : "";
		return first.WordListSet(0, words) == second.WordListSet(0, words);
	}
	if (id == Lexer::Lisp) {
		const char *lists[] = {"defun let quote format setf", "loop for when collect"};
		for (int slot = 0; slot < 2; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Lout) {
		const char *lists[] = {"@Begin @End @Include @Doc @Text", "// && := |", "def macro export"};
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 1 ? lists[slot] : "";
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Plm) {
		const char *words = options & 1 ? "procedure do end declare byte case while return" : "procedure end";
		return first.WordListSet(0, words) == second.WordListSet(0, words) &&
		       property("fold.comment", options & 1 ? "1" : "0") &&
		       property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::EScript) {
		const char *lists[] = {"print Print join", "var include", "program function if else elseif endif endprogram endfunction for endfor"};
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 2 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("escript.case.sensitive", options & 1 ? "1" : "0") &&
		       property("fold.compact", options & 2 ? "0" : "1");
	}
	if (id == Lexer::Spice || id == Lexer::Crontab || id == Lexer::Mmixal || id == Lexer::Csound) {
		const char *spice[] = {"tran ac dc end all", "sin pulse exp", "param temp all"};
		const char *crontab[] = {"Action Time IF THEN", "BEEP DELAY <JScript>", "ALL OnceADay"};
		const char *mmixal[] = {"ADD GET LOC TRAP BYTE 2ADDU", "rA rG rJ", "@ Data_Segment Fputs"};
		const char *csound[] = {"instr endin oscili out", "sr kr ksmps", "Custom"};
		const char *const *lists = mmixal;
		if (id == Lexer::Spice)
			lists = spice;
		else if (id == Lexer::Crontab)
			lists = crontab;
		else if (id == Lexer::Csound)
			lists = csound;
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 1 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Rust) {
		const char *lists[] = {"fn if else return match struct const let", "String u8 u32 Result", "^self crate", "test", "attribute", "custom", "reserve"};
		for (int slot = 0; slot < 7; ++slot) {
			if (first.WordListSet(slot, options & 1 ? "" : lists[slot]) != second.WordListSet(slot, options & 1 ? "" : lists[slot]))
				return false;
		}
		return property("fold.comment", "1") && property("fold.at.else", options & 2 ? "0" : "1") &&
			property("fold.compact", options & 8 ? "0" : "1") &&
			property("fold.rust.explicit.start", options & 16 ? "begin" : "") &&
			property("fold.rust.explicit.end", options & 16 ? "end" : "") &&
			property("fold.rust.explicit.anywhere", options & 16 ? "1" : "0");
	}
	if (id == Lexer::Conf) {
		const char *lists[] = {"listen documentroot servername options", "on off followsymlinks utf8"};
		const char *prefixes[] = {"^listen", "^follow"};
		for (int slot = 0; slot < 2; ++slot) {
			const char *words = options & 1 ? "" : options & 2 ? prefixes[slot] : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Asn1) {
		const char *lists[] = {"DEFINITIONS BEGIN END IMPORTS FROM", "SYNTAX STATUS DESCRIPTION",
			"current obsolete mandatory", "INTEGER OBJECT IDENTIFIER SEQUENCE"};
		const char *prefixes[] = {"^BEGIN", "^SYN", "^cur", "^INT"};
		for (int slot = 0; slot < 4; ++slot) {
			const char *words = options & 1 ? "" : options & 2 ? prefixes[slot] : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Kix || id == Lexer::Sorcus) {
		const char *kixLists[] = {"if endif else goto select case endselect", "abs len exist", "userid date error"};
		const char *kixPrefixes[] = {"^if", "^le", "^us"};
		const char *sorcusLists[] = {"MODE READ M7 SAME", "CHANNEL PARAMETER SAME", "ON OFF"};
		const char *sorcusPrefixes[] = {"^MO", "^CHA", "^OF"};
		const auto lists = id == Lexer::Kix ? kixLists : sorcusLists;
		const auto prefixes = id == Lexer::Kix ? kixPrefixes : sorcusPrefixes;
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 1 ? "" : options & 2 ? prefixes[slot] : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Inno) {
		const char *lists[] = {
			"code custommessages files ini messages registry setup",
			"appname appcopyright onlybelowversion wizardsmallimagefile",
			"destdir key onlybelowversion root source string valuetype",
			"define",
			"and begin break case const continue do downto else end except exit false finally for function "
				"if not of on or procedure repeat then to true try type until uses var while with",
			options & 2 ? "^my customword" : "",
		};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 1 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Smalltalk) {
		const char *lists[] = {
			"ifTrue: ifFalse: whileTrue: whileFalse: ifNil: ifNotNil: whileTrue whileFalse repeat isNil notNil",
			"", "^while #ignored", "ifTrue: Global false super",
		};
		const char *words = lists[options & 3];
		for (const char *value : {words, "", words, words}) {
			for (int slot : {0, 1, 64}) {
				if (first.WordListSet(slot, value) != second.WordListSet(slot, value))
					return false;
			}
		}
		return true;
	}
	if (id == Lexer::Batch) {
		const char *lists[] = {
			options & 2 ? "" : "call defined do echo else errorlevel exist exit for goto if in not set",
			options & 1 ? "start choice sample.cmd .\\sample.exe task ^util" : "",
		};
		for (int slot : {0, 1, 64}) {
			const char *words = slot < 2 ? lists[slot] : "unsupported";
			for (const char *value : {words, "", words, words}) {
				if (first.WordListSet(slot, value) != second.WordListSet(slot, value))
					return false;
			}
		}
		return true;
	}
	if (id == Lexer::R) {
		const char *lists[] = {"if", "abbreviate", "acme"};
		for (int slot = 0; slot < 3; ++slot) {
			const char *words = options & 8 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("lexer.r.escape.sequence", options & 1 ? "1" : "0") &&
		       property("fold.compact", options & 2 ? "1" : "0") &&
		       property("fold.at.else", options & 16 ? "1" : "0");
	}
	if (id == Lexer::Forth) {
		const char *lists[] = {
			"begin do else if loop +loop repeat then until while",
			"! @ . .s >in ?dup 2@ 2! 2dup 2drop 2over 2swap bye cr dup drop emit over rot space swap",
			": ;", "['] ascii char compile postpone to with", "include require",
			"\" .\" abort\" c\" s\" z\"",
		};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 8 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return true;
	}
	if (id == Lexer::Registry) {
		for (int slot : {0, 1, 64}) {
			if (first.WordListSet(slot, "unused") != second.WordListSet(slot, "unused"))
				return false;
		}
		return property("fold.compact", options & 2 ? "1" : "0");
	}
	if (id == Lexer::Cmake) {
		const char *lists[] = {options & 8 ? "message set" : "", "MSVC80 MSVC90 APPLE",
			options & 8 ? "customcommand" : ""};
		for (int slot = 0; slot < 3; ++slot) {
			if (first.WordListSet(slot, lists[slot]) != second.WordListSet(slot, lists[slot]))
				return false;
		}
		return property("fold.at.else", options & 16 ? "1" : "0");
	}
	if (id == Lexer::PowerShell) {
		const char *lists[] = {"break if else in local", "write-host write-output", "cd chdir cat",
			"mkdir prompt get-verb", "lexilla 7z", "synopsis"};
		for (int slot = 0; slot < 6; ++slot) {
			const char *words = options & 8 ? "" : lists[slot];
			if (first.WordListSet(slot, words) != second.WordListSet(slot, words))
				return false;
		}
		return property("fold.comment", options & 1 ? "1" : "0") &&
		       property("fold.compact", options & 2 ? "1" : "0") &&
		       property("fold.at.else", options & 16 ? "1" : "0");
	}
	if (id == Lexer::Json) {
		const char *words[] = {
			"false true null",
			"@id @context @type @value @language @container @list @set @reverse @index @base @vocab @graph",
		};
		for (int slot : {0, 1}) {
			if (first.WordListSet(slot, words[slot]) != second.WordListSet(slot, words[slot]))
				return false;
		}
		return property("lexer.json.escape.sequence", options & 1 ? "1" : "0") &&
		       property("lexer.json.allow.comments", options & 2 ? "1" : "0") &&
		       property("fold.compact", options & 8 ? "0" : "1");
	}
	if (id == Lexer::Yaml)
		return property("fold.comment.yaml", options & 2 ? "1" : "0");
	return id != Lexer::Props ||
	       (property("lexer.props.allow.initial.spaces", options & 1 ? "1" : "0") &&
	        property("fold.compact", options & 2 ? "1" : "0"));
}

// What runs, for the message about a comparison that does not return.
std::atomic<const void *> runningLexer, runningOriginal;
std::atomic<Sci_Position> runningStart, runningEnd;
std::atomic<bool> runningFold;

void Style(Scintilla::ILexer5 &lexer, FixtureDocument &doc, Sci_Position start, Sci_Position end) {
	const int initial = start > 0 ? doc.StyleAt(start - 1) : 0;
	runningLexer = &lexer;
	runningStart = start;
	runningEnd = end;
	runningFold = false;
	lexer.Lex(start, end - start, initial, &doc);
	runningFold = true;
	lexer.Fold(start, end - start, initial, &doc);
}

bool Compare(Lexer id, std::string_view text, Mode mode, int options, char *error, size_t capacity) {
	const auto &reference = Reference(id);
	LexerPtr original(reference.Create());
	LexerPtr ported(CreateLexer(reference.languageName));
	if (!original || !ported || !SameMetadata(*original, *ported)) {
		std::snprintf(error, capacity, "lexer missing or metadata changed");
		return false;
	}
	if (!Configure(*original, *ported, id, options)) {
		std::snprintf(error, capacity, "lexer property or keyword behavior changed");
		return false;
	}
	// Registry also writes the level for the line following the range.
	const bool followingFold = id == Lexer::Registry || id == Lexer::Avs || id == Lexer::Gui4Cli || id == Lexer::Dmap || id == Lexer::Pov || id == Lexer::Sinex || id == Lexer::Metapost || id == Lexer::Rebol || id == Lexer::Tal || id == Lexer::Tacl || id == Lexer::Sttxt || id == Lexer::Mssql || id == Lexer::Cil;
	FixtureDocument first(text, followingFold);
	FixtureDocument second(text, followingFold);
	if (id == Lexer::Null || id == Lexer::Indent) {
		for (auto *document : {&first, &second}) {
			document->StartStyling(0);
			document->SetStyleFor(document->Length(), 9);
		}
	}
	const auto compareState = [&](const FixtureDocument &expected, const FixtureDocument &actual, Sci_Position start, Sci_Position end) {
		if ((id == Lexer::Cpp || id == Lexer::CppNoCase) && expected.LexerChanges() != actual.LexerChanges()) {
			std::snprintf(error, capacity,
				"lexer-state invalidation trace for [%td, %td): expected %zu calls, got %zu",
				start, end, expected.LexerChanges().size(), actual.LexerChanges().size());
			return false;
		}
		for (Sci_Position byte = 0; byte < expected.Length(); ++byte) {
			if (expected.StyleAt(byte) != actual.StyleAt(byte)) {
				std::snprintf(error, capacity, "style at byte %td for [%td, %td): expected %u, got %u",
					byte, start, end, static_cast<unsigned char>(expected.StyleAt(byte)),
					static_cast<unsigned char>(actual.StyleAt(byte)));
				return false;
			}
			if (id == Lexer::Python && expected.IndicatorAt(byte) != actual.IndicatorAt(byte)) {
				std::snprintf(error, capacity, "indentation indicator at byte %td: expected %d, got %d",
					byte, expected.IndicatorAt(byte), actual.IndicatorAt(byte));
				return false;
			}
		}
		for (Sci_Position line = 0; line <= expected.LastLine() + followingFold; ++line) {
			if (expected.GetLevel(line) != actual.GetLevel(line)) {
				std::snprintf(error, capacity, "fold on line %td for [%td, %td): expected %x, got %x",
					line, start, end, expected.GetLevel(line), actual.GetLevel(line));
				return false;
			}
			if (line <= expected.LastLine() && expected.GetLineState(line) != actual.GetLineState(line)) {
				std::snprintf(error, capacity, "state on line %td for [%td, %td): expected %d, got %d",
					line, start, end, expected.GetLineState(line), actual.GetLineState(line));
				return false;
			}
		}
		return true;
	};
	const auto range = [&](Sci_Position start, Sci_Position end) {
		// The original TOML lexer can stop advancing at a synthetic range end
		// inside adjacent quotes. The separate Rust-only test checks that cut.
		const auto cut = static_cast<size_t>(end);
		if (id == Lexer::Toml && cut + 1 < text.size() &&
		    (text[cut] == '\'' || text[cut] == '"') && text[cut] == text[cut + 1])
			return true;
		// The original PowerShell loop can also stop advancing when an
		// artificial range cuts indentation inside a block comment.
		if (id == Lexer::PowerShell && mode == Mode::Partial && cut < text.size() &&
		    (text[cut] == ' ' || text[cut] == '\t'))
			return true;
		Style(*original, first, start, end);
		Style(*ported, second, start, end);
		return compareState(first, second, start, end);
	};

	switch (mode) {
	case Mode::Whole:
		return range(0, first.Length());
	case Mode::Lines:
		for (Sci_Position line = 0; line <= first.LastLine(); ++line) {
			if (!range(first.LineStart(line), first.LineStart(line + 1)))
				return false;
		}
		return true;
	case Mode::Partial:
		for (Sci_Position split : {1, 2, 7, 64, 4095, 4096, 4097}) {
			if (split < first.Length() && (!range(0, split) || !range(split, first.Length())))
				return false;
		}
		return range(0, first.Length());
	case Mode::Edited: {
		if (!range(0, first.Length()))
			return false;
		// Replace a token byte without changing line geometry. Keep the same
		// lexer instances and replay cached document state for an incremental pass.
		constexpr std::string_view editableDefinition = "#define EDITABLE ";
		const auto definition = id == Lexer::Cpp || id == Lexer::CppNoCase
			? text.find(editableDefinition) : std::string_view::npos;
		const auto edit = definition == std::string_view::npos
			? text.find_first_of("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", text.size() / 2)
			: definition + editableDefinition.size();
		if (edit >= text.size())
			return true;
		std::string replacement(text);
		replacement[edit] = replacement[edit] == '0' ? 'x' : '0';
		FixtureDocument editedOriginal(replacement, followingFold);
		FixtureDocument editedPort(replacement, followingFold);
		const auto prepare = [&](FixtureDocument &before, FixtureDocument &after) {
			std::vector<char> styles(before.Length());
			for (Sci_Position i = 0; i < before.Length(); ++i)
				styles[i] = static_cast<size_t>(i) == edit ? 0 : before.StyleAt(i);
			after.StartStyling(0);
			after.SetStyles(before.Length(), styles.data());
			if (id == Lexer::Python) {
				for (Sci_Position i = 0; i < before.Length(); ++i) {
					if (before.IndicatorAt(i))
						after.DecorationFillRange(i, before.IndicatorAt(i), 1);
				}
			}
			for (Sci_Position line = 0; line <= before.LastLine() + followingFold; ++line) {
				after.SetLevel(line, before.GetLevel(line));
				after.SetLineState(line, before.GetLineState(line));
			}
		};
		prepare(first, editedOriginal);
		prepare(second, editedPort);
		const auto start = first.LineStart(first.LineFromPosition(static_cast<Sci_Position>(edit)));
		Style(*original, editedOriginal, start, first.Length());
		Style(*ported, editedPort, start, first.Length());
		return compareState(editedOriginal, editedPort, start, first.Length());
	}
	}
	throw std::invalid_argument("Unknown styling mode");
}

bool CompareSearchResult(std::string_view text, unsigned options) {
	using Lexer = std::unique_ptr<Scintilla::ILexer5, void(*)(Scintilla::ILexer5*)>;
	const auto release = [](Scintilla::ILexer5 *lexer) { lexer->Release(); };
	Lexer original(lmSearchResultOriginal.Create(), release), ported(CreateLexer("searchResult"), release);
	if (!original || !ported || !SameMetadata(*original, *ported))
		return false;
	FixtureDocument first(text, true), second(text, true);
	std::vector<SearchResultMarkingLine> lines(static_cast<size_t>(first.LastLine()) + 1);
	for (Sci_Position line = 0; line <= first.LastLine(); ++line) {
		const auto start = first.LineStart(line);
		const auto end = first.LineEnd(line);
		if (start < end && text[start] == '\t') {
			const auto colon = text.find(':', start);
			const auto endColumn = static_cast<intptr_t>(end - start);
			const auto column = static_cast<intptr_t>(colon - start);
			if ((options & 2) && column + 3 < endColumn)
				lines[line]._segmentPostions.emplace_back(column + 2, column + 3);
			if ((options & 4) && endColumn > column + 5)
				lines[line]._segmentPostions.emplace_back(endColumn - 1, endColumn + (options & 8 ? 8 : 0));
		}
	}
	SearchResultMarkings markings{};
	markings._length = static_cast<intptr_t>(lines.size()) - (options & 32 ? 2 : 0);
	markings._markings = lines.data();
	char address[64];
	std::snprintf(address, sizeof address, "%p", static_cast<void *>(&markings));
	for (auto *lexer : {original.get(), ported.get()}) {
		if (!(options & 16))
			lexer->PropertySet("@MarkingsStruct", address);
		lexer->PropertySet("fold.compact", options & 1 ? "0" : "1");
	}
	const auto range = [&](Sci_Position start, Sci_Position end) {
		original->Lex(start, end - start, 0, &first);
		ported->Lex(start, end - start, 0, &second);
		original->Fold(start, end - start, 0, &first);
		ported->Fold(start, end - start, 0, &second);
	};
	if (options & 64) {
		for (Sci_Position line = 0; line <= first.LastLine(); ++line)
			range(first.LineStart(line), first.LineStart(line + 1));
	} else {
		range(0, first.Length());
	}
	for (Sci_Position position = 0; position < first.Length(); ++position) {
		if (first.StyleAt(position) != second.StyleAt(position)) {
			std::fprintf(stderr, "styles %u at %lld: %d vs %d\n", options, static_cast<long long>(position),
				first.StyleAt(position), second.StyleAt(position));
			return false;
		}
	}
	for (Sci_Position line = 0; line <= first.LastLine() + 1; ++line) {
		if (first.GetLevel(line) != second.GetLevel(line)) {
			std::fprintf(stderr, "folds %u at %lld: %x vs %x\n", options, static_cast<long long>(line),
				first.GetLevel(line), second.GetLevel(line));
			return false;
		}
	}
	return true;
}

bool SearchResultMalformedReturns() {
	const std::string text = "\tNo numbers here\n\tLine 1 without a colon\r\n\t" + std::string(10000, 'z')
		+ "\r  file\n\tLine 14: valid\n\t" + std::string(10000, 'x');
	FixtureDocument document(text, true);
	std::vector<SearchResultMarkingLine> lines(static_cast<size_t>(document.LastLine()) + 1);
	SearchResultMarkings markings{};
	markings._length = static_cast<intptr_t>(lines.size());
	markings._markings = lines.data();
	char address[64];
	std::snprintf(address, sizeof address, "%p", static_cast<void *>(&markings));
	const auto release = [](Scintilla::ILexer5 *lexer) { lexer->Release(); };
	std::unique_ptr<Scintilla::ILexer5, decltype(release)> ported(CreateLexer("searchResult"), release);
	if (!ported)
		return false;
	ported->PropertySet("@MarkingsStruct", address);
	Style(*ported, document, 0, document.Length());
	return document.StyleAt(document.LineStart(3)) == SCE_SEARCHRESULT_FILE_HEADER
		&& document.StyleAt(document.LineStart(4) + 6) == SCE_SEARCHRESULT_LINE_NUMBER
		&& document.StyleAt(document.LineStart(5)) == SCE_SEARCHRESULT_DEFAULT;
}
class EdifactDocument final : public FixtureDocument {
public:
	using FixtureDocument::FixtureDocument;
	void SCI_METHOD GetCharRange(char *buffer, Sci_Position position, Sci_Position length) const override {
		// Give the legacy lexer's out-of-range lookahead deterministic padding.
		std::fill_n(buffer, length, '\0');
		if (position >= 0 && position < Length())
			FixtureDocument::GetCharRange(buffer, position, std::min(length, Length() - position));
	}
};

bool CompareEdifact(std::string_view text, unsigned options) {
	using Lexer = std::unique_ptr<Scintilla::ILexer5, void(*)(Scintilla::ILexer5*)>;
	const auto release = [](Scintilla::ILexer5 *lexer) { lexer->Release(); };
	Lexer original(lmEDIFACTOriginal.Create(), release), ported(CreateLexer("edifact"), release);
	if (!original || !ported || !SameMetadata(*original, *ported))
		return false;
	EdifactDocument first(text, true), second(text, true);
	for (auto *lexer : {original.get(), ported.get()}) {
		if (std::string_view(lexer->PropertyNames()) != "fold\nlexer.edifact.highlight.un.all" ||
			lexer->PropertyType("fold") != SC_TYPE_BOOLEAN || lexer->DescribeWordListSets() ||
			lexer->WordListSet(0, "nothing") != -1)
			return false;
		if (lexer->PropertySet("fold", options & 1 ? "1" : "0") != 0 ||
			lexer->PropertySet("lexer.edifact.highlight.un.all", options & 2 ? "true" : "0") != 0 ||
			std::string_view(lexer->PropertyGet("fold")) != (options & 1 ? "1" : "0") ||
			std::string_view(lexer->PropertyGet("lexer.edifact.highlight.un.all")) != (options & 2 ? "1" : "0"))
			return false;
	}
	const auto equal = [&] {
		for (Sci_Position position = 0; position < first.Length(); ++position) {
			if (first.StyleAt(position) != second.StyleAt(position)) {
				std::fprintf(stderr, "styles %u at %lld: %d vs %d\n", options, static_cast<long long>(position),
					first.StyleAt(position), second.StyleAt(position));
				return false;
			}
		}
		for (Sci_Position line = 0; line <= first.LastLine() + 1; ++line) {
			if (first.GetLevel(line) != second.GetLevel(line)) {
				std::fprintf(stderr, "fold %u at %lld: %x vs %x\n", options, static_cast<long long>(line),
					first.GetLevel(line), second.GetLevel(line));
				return false;
			}
		}
		return true;
	};
	const auto range = [&](Sci_Position start, Sci_Position end) {
		original->Lex(start, end - start, 0, &first);
		ported->Lex(start, end - start, 0, &second);
		original->Fold(start, end - start, 0, &first);
		ported->Fold(start, end - start, 0, &second);
		return equal();
	};
	if (options & 4) {
		for (Sci_Position line = 0; line < first.LastLine(); ++line) {
			if (!range(first.LineStart(line), first.LineStart(line + 1)))
				return false;
		}
	} else if (options & 8) {
		for (const Sci_Position split : {1, 2, 7, 9, 17, 32, 64, 99}) {
			if (split >= first.Length())
				break;
			if (!range(0, split) || !range(split, first.Length()))
				return false;
		}
	} else {
		return range(0, first.Length());
	}
	return true;
}

bool EdifactShortRangesReturn() {
	for (std::string_view text : {"U", "UN", "UNA", "UNH", "UNA:+", " \r\nUNA:+", "UNH+?", " \r\n"})
	{
		FixtureDocument document(text);
		const auto release = [](Scintilla::ILexer5 *lexer) { lexer->Release(); };
		std::unique_ptr<Scintilla::ILexer5, decltype(release)> ported(CreateLexer("edifact"), release);
		if (!ported)
			return false;
		ported->PropertySet("fold", "1");
		for (Sci_Position end=0; end<=document.Length(); ++end) {
			ported->Lex(0, end, 0, &document);
			ported->Fold(0, end, 0, &document);
		}
	}
	return true;
}
}

extern "C" bool notex_compare_edifact_reference(const char *text, size_t length, unsigned options) noexcept {
	try {
		return CompareEdifact(std::string_view(text, length), options);
	} catch (...) {
		return false;
	}
}

extern "C" bool notex_edifact_short_ranges_return() noexcept {
	try {
		return EdifactShortRangesReturn();
	} catch (...) {
		return false;
	}
}


extern "C" bool notex_compare_search_result_reference(const char *text, size_t length, unsigned options) noexcept {
	try {
		return CompareSearchResult(std::string_view(text, length), options);
	} catch (...) {
		return false;
	}
}

extern "C" bool notex_search_result_malformed_returns() noexcept {
	try {
		return SearchResultMalformedReturns();
	} catch (...) {
		return false;
	}
}





extern "C" bool notex_metapost_limits_return() noexcept {
	try {
		LexerPtr lexer(CreateLexer("metapost"));
		if (!lexer)
			return false;
		const std::string text = std::string(10'000, 'a') + "\ntextext\n";
		for (const char *interface : {"2147483647", "-2147483648"}) {
			lexer->PropertySet("lexer.metapost.interface.default", interface);
			FixtureDocument document(text);
			Style(*lexer, document, 0, document.Length());
			if (document.StyleAt(0) != SCE_METAPOST_TEXT || document.StyleAt(10'001) != SCE_METAPOST_TEXT)
				return false;
		}
		return true;
	} catch (...) {
		return false;
	}
}



extern "C" bool notex_x12_partial_ranges_return(const char *data, size_t length) noexcept {
	try {
		class CheckedDocument final : public FixtureDocument {
		public:
			using FixtureDocument::FixtureDocument;
			bool SCI_METHOD SetStyleFor(Sci_Position length, char style) override {
				if (length < 0)
					throw std::out_of_range("negative style length");
				return FixtureDocument::SetStyleFor(length, style);
			}
		};
		LexerPtr lexer(CreateLexer("x12"));
		if (!lexer)
			return false;
		lexer->PropertySet("fold", "1");
		const std::string_view text(data, length);
		CheckedDocument valid(text);
		Style(*lexer, valid, 0, valid.Length());
		for (const size_t cut : {0, 1, 3, 104, 105, 108, 109, 110}) {
			if (cut > text.size())
				return false;
			CheckedDocument truncated(text.substr(0, cut));
			for (Sci_Position end = 0; end <= truncated.Length(); ++end)
				Style(*lexer, truncated, 0, end);
			if (cut > 0 && cut <= 108 && truncated.StyleAt(0) != SCE_X12_BAD)
				return false;
		}
		for (const Sci_Position split : {1, 7, 103, 105, 106, 121, 143}) {
			if (split < valid.Length()) {
				Style(*lexer, valid, 0, split);
				Style(*lexer, valid, split, valid.Length());
			}
		}
		return true;
	} catch (...) {
		return false;
	}
}


extern "C" bool notex_caml_eof_returns() noexcept {
	try {
		LexerPtr lexer(CreateLexer("caml"));
		if (!lexer)
			return false;
		for (const char *words : {"", "andalso"}) {
			lexer->WordListSet(0, words);
			for (std::string_view text : {"0", "0w", "0x", "++", "#", "'x", "(* (* "}) {
				FixtureDocument document(text);
				lexer->Lex(0, document.Length(), 0, &document);
			}
		}
		return true;
	} catch (...) {
		return false;
	}
}


extern "C" bool notex_sml_eof_returns() noexcept {
	try {
		for (std::string_view text : {"!", "++", "#", "0", "[]",
			"(* unfinished\r\n(* one (* two (* three (* four *) three *) two *) one *)\r\nval _ = map (fn x => x + 1) []\r\n# no 1 x @ [] () [ ] ( )"}) {
			FixtureDocument document(text);
			const auto release = [](Scintilla::ILexer5 *lexer) { lexer->Release(); };
			std::unique_ptr<Scintilla::ILexer5, decltype(release)> lexer(CreateLexer("SML"), release);
			if (!lexer)
				return false;
			lexer->Lex(0, document.Length(), 0, &document);
		}
		return true;
	} catch (...) {
		return false;
	}
}


extern "C" bool notex_compare_lexer_reference(int lexer, const char *text, size_t length, int mode,
                                             int options, char *error, size_t capacity) noexcept {
	try {
		return Compare(static_cast<Lexer>(lexer), std::string_view(text, length),
			static_cast<Mode>(mode), options, error, capacity);
	} catch (const std::exception &exception) {
		std::snprintf(error, capacity, "native exception: %s", exception.what());
	} catch (...) {
		std::snprintf(error, capacity, "unknown native exception");
	}
	return false;
}

extern "C" bool notex_check_lexer_reference_unwind(int lexer) noexcept {
	try {
		const auto id = static_cast<Lexer>(lexer);
		const auto &reference = Reference(id);
		LexerPtr ported(CreateLexer(reference.languageName));
		if (ported) {
			// TOML consults the Accessor during a quoted value. A lone bare
			// character can be processed using only GetCharacterAndWidth.
			const char *text = "x";
			if (id == Lexer::Toml)
				text = "x = \"\"\"triple\"\"\"";
			else if (id == Lexer::PowerShell)
				text = "Write-Host \"native\"";
			else if (id == Lexer::Registry)
				text = "\"name\"=\"test\"";
			else if (id == Lexer::Forth)
				text = "word ";
			else if (id == Lexer::R)
				text = "r\"(value)\"";
			else if (id == Lexer::Smalltalk)
				text = "1.2";
			else if (id == Lexer::Kix)
				text = "word ";
			else if (id == Lexer::Asn1)
				text = "INTEGER ";
			else if (id == Lexer::Sorcus)
				text = "MODE ";
			else if (id == Lexer::Po)
				text = "msgid \"message\"";
			else if (id == Lexer::Spice)
				text = ".tran 1e-3";
			else if (id == Lexer::Mmixal)
				text = "@i sample";
			else if (id == Lexer::Csound)
				text = "instr 1";
			else if (id == Lexer::EScript)
				text = "program body";
			ThrowingDocument doc(text, id == Lexer::Spice || id == Lexer::Mmixal || id == Lexer::Csound || id == Lexer::EScript || id == Lexer::Lout || id == Lexer::Eiffel || id == Lexer::EiffelKeywords || id == Lexer::BibTex || id == Lexer::Stata || id == Lexer::Ave || id == Lexer::Gap || id == Lexer::Asy || id == Lexer::Apdl || id == Lexer::Sas || id == Lexer::Avs || id == Lexer::Gui4Cli || id == Lexer::Dmis || id == Lexer::Specman || id == Lexer::Dmap || id == Lexer::Pov || id == Lexer::Sml || id == Lexer::Rebol || id == Lexer::Sttxt || id == Lexer::Ada);
			ported->Lex(0, doc.Length(), 0, &doc);
		}
	} catch (const InjectedDocumentError &) {
		return true;
	} catch (...) {
	}
	return false;
}

extern "C" bool notex_toml_partial_quote_cut_returns() noexcept {
	try {
		LexerPtr ported(CreateLexer("toml"));
		if (ported) {
			FixtureDocument doc("k = \"\"\"a\"\"\"\"\"\n");
			ported->Lex(8, 1, SCE_TOML_TRIPLE_STRING_DQ, &doc);
			return doc.StyleAt(8) == SCE_TOML_TRIPLE_STRING_DQ && doc.StyleAt(9) == 0;
		}
	} catch (...) {
	}
	return false;
}

extern "C" bool notex_powershell_partial_comment_cut_returns() noexcept {
	try {
		LexerPtr ported(CreateLexer("powershell"));
		if (ported) {
			FixtureDocument doc("<#\n    hi\n#>\n");
			ported->Lex(3, 1, SCE_POWERSHELL_COMMENTSTREAM, &doc);
			return doc.StyleAt(3) == SCE_POWERSHELL_COMMENTSTREAM && doc.StyleAt(4) == 0;
		}
	} catch (...) {
	}
	return false;
}

extern "C" bool notex_plain_initial_empty_indent_is_safe() noexcept {
	try {
		LexerPtr ported(CreateLexer("indent"));
		if (!ported)
			return false;
		FixtureDocument document("\r\nroot\n  child\nend\n");
		ported->PropertySet("fold", "1");
		ported->Lex(0, document.Length(), 0, &document);
		ported->Fold(0, document.Length(), 0, &document);
		// The original reads before position zero if the first line is empty.
		return document.GetLevel(0) == (SC_FOLDLEVELBASE | SC_FOLDLEVELWHITEFLAG) &&
			document.GetLevel(1) == (SC_FOLDLEVELBASE | SC_FOLDLEVELHEADERFLAG) &&
			document.GetLevel(2) == SC_FOLDLEVELBASE + 2 &&
			document.GetLevel(3) == SC_FOLDLEVELBASE;
	} catch (...) {
		return false;
	}
}

extern "C" void notex_lexer_comparison_stage(char *text, size_t capacity) noexcept {
    const void *lexer = runningLexer;
    std::snprintf(text, capacity, "the %s lexer, %s [%td,%td)", lexer == runningOriginal ? "original" : "ported",
        runningFold ? "folding" : "styling", static_cast<ptrdiff_t>(runningStart), static_cast<ptrdiff_t>(runningEnd));
}

extern "C" bool notex_compare_named_lexer(
    const char *name, const char *text, size_t length, int mode,
    const char *const *keywords, size_t keywordCount,
    const char *const *propertyNames, const char *const *propertyValues, size_t propertyCount,
    char *error, size_t capacity) noexcept {
    try {
        const auto *reference = NotexPortedReference(name);
        if (!reference) {
            std::snprintf(error, capacity, "missing original factory for %s", name);
            return false;
        }
        if (!SameText(LexerNameFromID(reference->GetLanguage()), name)) {
            std::snprintf(error, capacity, "numeric catalogue lookup differs for %s (ID %d)", name, reference->GetLanguage());
            return false;
        }
        LexerPtr original(reference->Create()), ported(CreateLexer(name));
        runningOriginal = original.get();
        if (!original || !ported || !SameMetadata(*original, *ported)) {
            std::snprintf(error, capacity, "lexer missing or native metadata differs");
            return false;
        }
        for (size_t slot = 0; slot < keywordCount; ++slot) {
            if (original->WordListSet(static_cast<int>(slot), keywords[slot]) !=
                ported->WordListSet(static_cast<int>(slot), keywords[slot])) {
                std::snprintf(error, capacity, "keyword return differs for slot %zu", slot);
                return false;
            }
        }
        for (size_t index = 0; index < propertyCount; ++index) {
            const char *key = propertyNames[index], *value = propertyValues[index];
            if (original->PropertySet(key, value) != ported->PropertySet(key, value) ||
                original->PropertyType(key) != ported->PropertyType(key) ||
                !SameText(original->PropertyGet(key), ported->PropertyGet(key)) ||
                !SameText(original->DescribeProperty(key), ported->DescribeProperty(key))) {
                std::snprintf(error, capacity, "property ABI differs for %s", key);
                return false;
            }
        }
        FixtureDocument first(std::string_view(text, length), true), second(std::string_view(text, length), true);
        const auto equal = [&](FixtureDocument &expected, FixtureDocument &actual, Sci_Position start, Sci_Position end) {
            for (Sci_Position byte = 0; byte < expected.Length(); ++byte) {
                if (expected.StyleAt(byte) != actual.StyleAt(byte) ||
                    expected.IndicatorAt(byte) != actual.IndicatorAt(byte)) {
                    std::snprintf(error, capacity, "style byte %td in [%td,%td): expected %u got %u",
                        byte, start, end, static_cast<unsigned char>(expected.StyleAt(byte)),
                        static_cast<unsigned char>(actual.StyleAt(byte)));
                    return false;
                }
            }
            for (Sci_Position line = 0; line <= expected.LastLine() + 1; ++line) {
                if (expected.GetLevel(line) != actual.GetLevel(line) ||
                    expected.GetLineState(line) != actual.GetLineState(line)) {
                    std::snprintf(error, capacity, "line %td in [%td,%td): fold %x/%x state %x/%x",
                        line, start, end, expected.GetLevel(line), actual.GetLevel(line),
                        expected.GetLineState(line), actual.GetLineState(line));
                    return false;
                }
            }
            if (expected.LexerChanges() != actual.LexerChanges()) {
                std::snprintf(error, capacity, "incremental invalidation trace differs");
                return false;
            }
            return true;
        };
        const auto range = [&](Sci_Position start, Sci_Position end) {
            Style(*original, first, start, end);
            Style(*ported, second, start, end);
            return equal(first, second, start, end);
        };
        if (mode == 4) {
            for (Sci_Position split : {1, 2, 7, 64, 255, 4095, 4096, 4097}) {
                if (split < second.Length()) {
                    FixtureDocument cut(std::string_view(text, length), true);
                    Style(*ported, cut, 0, split);
                    for (Sci_Position byte = split; byte < cut.Length(); ++byte) {
                        if (cut.StyleAt(byte) != 0) {
                            std::snprintf(error, capacity, "partial request styled beyond boundary %td", split);
                            return false;
                        }
                    }
                    Style(*ported, cut, split, cut.Length());
                }
            }
            Style(*ported, second, 0, second.Length());
            return true;
        }
        switch (static_cast<Mode>(mode)) {
        case Mode::Whole:
            return range(0, first.Length());
        case Mode::Lines:
            for (Sci_Position line = 0; line <= first.LastLine(); ++line) {
                if (!range(first.LineStart(line), first.LineStart(line + 1)))
                    return false;
            }
            return true;
        case Mode::Partial:
            for (Sci_Position split : {1, 2, 7, 64, 255, 4095, 4096, 4097}) {
                if (split < first.Length() && (!range(0, split) || !range(split, first.Length())))
                    return false;
            }
            return range(0, first.Length());
        case Mode::Edited: {
            if (!range(0, first.Length()))
                return false;
            std::string replacement(text, length);
            const auto edit = replacement.find_first_of("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", length / 2);
            if (edit == std::string::npos)
                return true;
            replacement[edit] = replacement[edit] == '0' ? 'x' : '0';
            FixtureDocument editedOriginal(replacement, true), editedPort(replacement, true);
            const auto copy = [&](FixtureDocument &before, FixtureDocument &after) {
                std::vector<char> styles(static_cast<size_t>(before.Length()));
                for (Sci_Position byte = 0; byte < before.Length(); ++byte)
                    styles[byte] = static_cast<size_t>(byte) == edit ? 0 : before.StyleAt(byte);
                after.StartStyling(0);
                after.SetStyles(before.Length(), styles.data());
                for (Sci_Position line = 0; line <= before.LastLine() + 1; ++line) {
                    after.SetLevel(line, before.GetLevel(line));
                    after.SetLineState(line, before.GetLineState(line));
                }
            };
            copy(first, editedOriginal);
            copy(second, editedPort);
            const auto start = first.LineStart(first.LineFromPosition(static_cast<Sci_Position>(edit)));
            Style(*original, editedOriginal, start, first.Length());
            Style(*ported, editedPort, start, first.Length());
            return equal(editedOriginal, editedPort, start, first.Length());
        }
        }
        throw std::invalid_argument("unknown comparison mode");
    } catch (const std::exception &exception) {
        std::snprintf(error, capacity, "native exception: %s", exception.what());
    } catch (...) {
        std::snprintf(error, capacity, "unknown native exception");
    }
    return false;
}
