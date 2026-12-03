// Standalone native comparison for the HTML family and its incremental styles.

#include <array>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "LexerModule.h"
#include "TestDocument.h"

extern const Lexilla::LexerModule lmHTML, lmXML, lmPHPSCRIPT;
extern const Lexilla::LexerModule lmHTMLOriginal, lmXMLOriginal, lmPHPSCRIPTOriginal;

namespace {

struct LexerRelease {
	void operator()(Scintilla::ILexer5 *lexer) const noexcept { lexer->Release(); }
};
using LexerPtr = std::unique_ptr<Scintilla::ILexer5, LexerRelease>;

class HtmlTestDocument final : public TestDocument {
	bool dbcsCodePage;
public:
	explicit HtmlTestDocument(bool dbcs) : dbcsCodePage(dbcs) {}
	int SCI_METHOD CodePage() const override {
		return dbcsCodePage ? 932 : TestDocument::CodePage();
	}
	bool SCI_METHOD IsDBCSLeadByte(char ch) const override {
		const auto byte = static_cast<unsigned char>(ch);
		return dbcsCodePage && ((byte >= 0x81 && byte <= 0x9f) || (byte >= 0xe0 && byte <= 0xfc));
	}
};

void Configure(Scintilla::ILexer5 &lexer, unsigned variant) {
	for (const char *option : {"fold", "fold.html", "fold.hypertext.comment", "fold.hypertext.heredoc"})
		lexer.PropertySet(option, "1");
	lexer.PropertySet("html.tags.case.sensitive", variant == 1 ? "1" : "0");
	lexer.PropertySet("lexer.html.mako", (variant == 2 || variant == 7) ? "1" : "0");
	lexer.PropertySet("lexer.html.django", (variant == 3 || variant == 7) ? "1" : "0");
	lexer.PropertySet("asp.default.language", variant == 3 ? "2" : variant == 6 ? "3" : "1");
	lexer.PropertySet("fold.xml.at.tag.open", variant == 4 ? "1" : "0");
	if (variant == 5) {
		lexer.PropertySet("lexer.html.allow.php", "0");
		lexer.PropertySet("lexer.xml.allow.php", "0");
		lexer.PropertySet("lexer.html.allow.asp", "0");
		lexer.PropertySet("lexer.xml.allow.asp", "0");
		lexer.PropertySet("lexer.xml.allow.scripts", "0");
	}
	if (variant == 6) {
		lexer.PropertySet("lexer.html.allow.php", "1");
		lexer.PropertySet("lexer.xml.allow.php", "1");
		lexer.PropertySet("fold.html.preprocessor", "0");
		lexer.PropertySet("fold.compact", "0");
	}
	lexer.WordListSet(0, "html head body div h1 span script style br input src href type language runat id title class");
	lexer.WordListSet(1, "let const var function return if for new class async await");
	lexer.WordListSet(2, "rem dim as sub if then end");
	lexer.WordListSet(3, "class def pass return if else for import");
	lexer.WordListSet(4, "php echo class function return if true false foreach");
	lexer.WordListSet(5, "DOCTYPE ELEMENT ATTLIST ENTITY NOTATION");
	for (const auto &[base, identifiers] : std::array<std::pair<int, const char *>, 7>{{
		{SCE_H_TAG, "Custom"},
		{SCE_H_ATTRIBUTE, "data-built div.special"},
		{SCE_HJ_WORD, "Client"},
		{SCE_HJA_WORD, "Server"},
		{SCE_HB_WORD, "customVB"},
		{SCE_HP_WORD, "CustomPython"},
		{SCE_HPHP_WORD, "customPHP"},
	}}) {
		const int style = lexer.AllocateSubStyles(base, 1);
		if (style >= 0)
			lexer.SetIdentifiers(style, identifiers);
	}
}

void Style(Scintilla::ILexer5 &lexer, TestDocument &doc, Sci_Position start, Sci_Position end) {
	const unsigned char previous = start ? doc.StyleAt(start - 1) : 0;
	lexer.Lex(start, end - start, previous, &doc);
	lexer.Fold(start, end - start, previous, &doc);
}

bool Compare(const Lexilla::LexerModule &original, const Lexilla::LexerModule &ported,
	std::string_view text, std::string_view label, unsigned variant, bool partial, bool dbcs = false) {
	LexerPtr first{original.Create()};
	LexerPtr second{ported.Create()};
	Configure(*first, variant);
	Configure(*second, variant);
	HtmlTestDocument expected(dbcs);
	HtmlTestDocument actual(dbcs);
	expected.Set(text);
	actual.Set(text);

	const auto compareState = [&](Sci_Position start, Sci_Position end) {
		for (Sci_Position at = 0; at < expected.Length(); ++at) {
			const unsigned char originalStyle = expected.StyleAt(at);
			const unsigned char rustStyle = actual.StyleAt(at);
			if (originalStyle != rustStyle) {
				std::fprintf(stderr, "%s %.*s variant=%u [%td,%td) byte %td: style %u != %u\n",
					original.languageName, static_cast<int>(label.size()), label.data(), variant,
					start, end, at, originalStyle, rustStyle);
				return false;
			}
		}
		for (Sci_Position line = 0; line <= expected.MaxLine(); ++line) {
			if (expected.GetLevel(line) != actual.GetLevel(line)
				|| expected.GetLineState(line) != actual.GetLineState(line)) {
				std::fprintf(stderr, "%s %.*s variant=%u [%td,%td) line %td: fold/state differs\n",
					original.languageName, static_cast<int>(label.size()), label.data(), variant,
					start, end, line);
				return false;
			}
		}
		return true;
	};
	const auto compareRange = [&](Sci_Position start, Sci_Position end) {
		Style(*first, expected, start, end);
		Style(*second, actual, start, end);
		return compareState(start, end);
	};
	if (!partial)
		return compareRange(0, expected.Length());
	for (Sci_Position line = 0; line <= expected.MaxLine(); ++line) {
		const auto start = expected.LineStart(line);
		const auto end = expected.LineStart(line + 1);
		if (end > start && !compareRange(start, end))
			return false;
	}
	for (Sci_Position line = expected.MaxLine(); line >= 0; --line) {
		const auto start = expected.LineStart(line);
		if (start < expected.Length() && !compareRange(start, expected.Length()))
			return false;
	}
	return true;
}

int RunHtmlFixtures(int argc, const char *const *argv) {
	constexpr std::string_view embedded =
		"<!DOCTYPE html>\r\n<html attr=9><body id='x' special='Y'>\r\n"
		"<custom-element data-built='1'><CUSTOM/><div SPECIAL=7> &amp; &invalid<foo/>\r\n"
		"<script type=\"module\">\r\n"
		"let Client = /a[bc]/g; const v = `head ${2 + 1} tail`;\r\n"
		"/* fold this\r\n comment */\r\nfunction fun() { return 42; }\r\n</script>\r\n"
		"<script language='VBScript'>\r\nDim customVB\r\nREM comment\r\n</script>\r\n"
		"<script language='python'>\r\nclass Cat:\r\n  def cat():\r\n    return CustomPython\r\n</script>\r\n"
		"<script runat='server'>function Server() { return 'x'; }</script>\r\n"
		"<?php echo \"Welcome $name\"; customPHP(); ?>\r\n"
		"<?= 0xff + .5 + 1.5e-2 + 0o70 + 0b1010 + 0777 ?>\r\n"
		"<% function Server() { return 1; } %>\r\n</body></html>";
	constexpr std::string_view xml =
		"<?xml version='1.0'?>\r\n<!DOCTYPE r [\r\n"
		"<!ELEMENT r (#PCDATA)>\r\n"
		"<!ENTITY name 'a'>\r\n]>\r\n"
		"<r id=\"x\"><![CDATA[ <x> &foo </x> ]]></r>\r\n";
	constexpr std::string_view php =
		"<?php\nfunction next($a) {\n"
		" echo \"hello $name {$a[0]} \\$literal\";\n"
		" $x = <<<NOW\n  interpolates $name\nNOW;\n"
		" $y = <<<'RAW'\n  literal $name\nRAW;\n"
		" $z = <<<\"VALID\"\r\n  text\r\nVALID;\r\n"
		" $malformed = <<<'NO-WAY'\nNO-WAY;\n"
		" $open = <<<RAW-SHAPE\n  $var\nRAW-SHAPE;\n"
		" return 08 + 1__2 + 3_141 + 2e + 0x_1 + 0o8 + 2. + 1e+3;\n}\n?>";
	constexpr std::string_view templates =
		"{% if var %}<b>{{ count }}</b>{% endif %}\n"
		"<%def name='one()'>\n${thing}\n</%def>\n## my comment\n";
	unsigned comparisons = 0;
	for (const auto &[original, ported] : std::array<std::pair<const Lexilla::LexerModule *,
		const Lexilla::LexerModule *>, 3>{{
			{&lmHTMLOriginal, &lmHTML}, {&lmXMLOriginal, &lmXML}, {&lmPHPSCRIPTOriginal, &lmPHPSCRIPT},
		}}) {
		for (unsigned variant = 0; variant < 8; ++variant) {
			for (const auto &[label, sample] : std::array<std::pair<std::string_view, std::string_view>, 4>{{
				{"embedded", embedded}, {"xml", xml}, {"php", php}, {"templates", templates},
			}}) {
				for (const bool partial : {false, true}) {
					if (!Compare(*original, *ported, sample, label, variant, partial))
						return 1;
					++comparisons;
				}
			}
		}
		constexpr std::string_view dbcs =
			"<div title='ascii \x81\x5c test'>  \x81\x7b text</div>\r\n"
			"<script>const k = 'one \x81\x5c two';</script>\n";
		for (const bool partial : {false, true}) {
			if (!Compare(*original, *ported, dbcs, "Shift-JIS", 0, partial, true))
				return 1;
			++comparisons;
		}
		for (int index = 1; index < argc; ++index) {
			std::ifstream input(argv[index], std::ios::binary);
			if (!input)
				return 2;
			const std::string sample{std::istreambuf_iterator<char>(input), {}};
			for (const bool partial : {false, true}) {
				if (!Compare(*original, *ported, sample, argv[index], 0, partial))
					return 1;
				++comparisons;
			}
		}
	}
	std::printf("PASS %u native HTML/XML/PHP differential fixture runs\n", comparisons);
	return 0;
}

}

extern "C" bool notex_compare_html_lexer_family() noexcept {
	try {
		return RunHtmlFixtures(0, nullptr) == 0;
	} catch (...) {
		return false;
	}
}

#if defined(NOTEX_HTML_REFERENCE_STANDALONE)
int main(int argc, char **argv) {
	return RunHtmlFixtures(argc, argv);
}
#endif
