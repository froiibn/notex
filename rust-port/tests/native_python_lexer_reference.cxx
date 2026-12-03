// Standalone comparison of the Rust Python lexer and the original Lexilla factory.

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "LexerModule.h"
#include "TestDocument.h"

extern const Lexilla::LexerModule lmPython;
extern const Lexilla::LexerModule lmPythonOriginal;

namespace {

using Scintilla::ILexer5;

struct Release {
	void operator()(ILexer5 *lexer) const noexcept { lexer->Release(); }
};
using Lexer = std::unique_ptr<ILexer5, Release>;

struct Document : TestDocument {
	std::vector<int> indicators;
	int currentIndicator = -1;

	void Set(std::string_view text) {
		TestDocument::Set(text);
		indicators.assign(text.size(), 0);
	}

	void SCI_METHOD DecorationSetCurrentIndicator(int indicator) override {
		currentIndicator = indicator;
	}

	void SCI_METHOD DecorationFillRange(Sci_Position start, int value, Sci_Position length) override {
		if (currentIndicator == 1 && start >= 0 && length > 0 && start < Length()) {
			std::fill(indicators.begin() + start,
				indicators.begin() + std::min(Length(), start + length), value);
		}
	}
};

struct ThrowingDocument : TestDocument {
	mutable std::uint32_t readCount = 0;

	int SCI_METHOD GetCharacterAndWidth(Sci_Position position, Sci_Position *width) const override {
		if (readCount == 3)
			throw std::runtime_error("fixture native read failure");
		++readCount;
		return TestDocument::GetCharacterAndWidth(position, width);
	}
};

bool Compare(const Document &original, const Document &ported, std::string_view label, unsigned options,
		Sci_Position start, Sci_Position end) {
	for (Sci_Position position = 0; position < original.Length(); ++position) {
		const int expected = static_cast<unsigned char>(original.StyleAt(position));
		const int actual = static_cast<unsigned char>(ported.StyleAt(position));
		if (expected != actual) {
			std::fprintf(stderr, "%.*s options %u range %lld-%lld style at %lld: %d vs %d\n",
				static_cast<int>(label.size()), label.data(), options, start, end, position, expected, actual);
			return false;
		}
	}
	for (Sci_Position line = 0; line <= original.MaxLine(); ++line) {
		const int expected = original.GetLevel(line);
		const int actual = ported.GetLevel(line);
		if (expected != actual || original.GetLineState(line) != ported.GetLineState(line)) {
			std::fprintf(stderr, "%.*s options %u range %lld-%lld fold at %lld: %x vs %x\n",
				static_cast<int>(label.size()), label.data(), options, start, end, line, expected, actual);
			return false;
		}
	}
	if (original.indicators != ported.indicators) {
		std::fprintf(stderr, "%.*s options %u range %lld-%lld indentation indicators differ\n",
			static_cast<int>(label.size()), label.data(), options, start, end);
		return false;
	}
	return true;
}

bool Exercise(std::string_view text, std::string_view label, unsigned options) {
	Lexer original(lmPythonOriginal.Create());
	Lexer ported(lmPython.Create());
	const char *const keywords = "and as async await case cdef cimport class cpdef def else elif for from if import "
		"in match not pass print return with yield";
	for (auto *lexer : {original.get(), ported.get()}) {
		lexer->WordListSet(0, keywords);
		lexer->WordListSet(1, "hilight open print myAttr");
		const int subStyle = lexer->AllocateSubStyles(SCE_P_IDENTIFIER, 1);
		if (subStyle != 128)
			return false;
		lexer->SetIdentifiers(subStyle, "additional classified subtle");
		lexer->PropertySet("fold", "1");
		lexer->PropertySet("fold.compact", options & 1 ? "1" : "0");
		lexer->PropertySet("fold.quotes.python", options & 2 ? "1" : "0");
		lexer->PropertySet("lexer.python.strings.f.pep.701", options & 4 ? "0" : "1");
		lexer->PropertySet("lexer.python.literals.binary", options & 8 ? "0" : "1");
		lexer->PropertySet("lexer.python.strings.over.newline", options & 16 ? "1" : "0");
		lexer->PropertySet("lexer.python.keywords2.no.sub.identifiers", options & 32 ? "1" : "0");
		lexer->PropertySet("lexer.python.identifier.attributes", options & 32 ? "2" : "1");
		lexer->PropertySet("lexer.python.decorator.attributes", options & 32 ? "1" : "2");
		lexer->PropertySet("lexer.python.unicode.identifiers", options & 64 ? "0" : "1");
		lexer->PropertySet("lexer.python.strings.u", options & 128 ? "0" : "1");
		lexer->PropertySet("lexer.python.strings.b", options & 128 ? "0" : "1");
		lexer->PropertySet("lexer.python.strings.f", options & 128 ? "0" : "1");
		lexer->PropertySet("lexer.python.strings.t", options & 128 ? "0" : "1");
		lexer->PropertySet("tab.timmy.whinge.level", (std::string(1, '0' + (options % 5))).c_str());
	}
	if (original->PrimaryStyleFromStyle(128) != ported->PrimaryStyleFromStyle(128)
		|| original->StyleFromSubStyle(128) != ported->StyleFromSubStyle(128)
		|| original->LineEndTypesSupported() != ported->LineEndTypesSupported()
		|| std::string_view(original->PropertyNames()) != ported->PropertyNames()
		|| std::string_view(original->DescribeWordListSets()) != ported->DescribeWordListSets())
		return false;
	Document reference;
	Document rust;
	reference.Set(text);
	rust.Set(text);
	const auto compare_range = [&](Sci_Position start, Sci_Position end) {
		original->Lex(start, end - start, reference.StyleAt(start - 1), &reference);
		ported->Lex(start, end - start, rust.StyleAt(start - 1), &rust);
		original->Fold(start, end - start, 0, &reference);
		ported->Fold(start, end - start, 0, &rust);
		return Compare(reference, rust, label, options, start, end);
	};
	if (options % 3 == 0) {
		return compare_range(0, reference.Length());
	}
	if (options % 3 == 1) {
		for (Sci_Position line = 0; line < reference.MaxLine(); ++line) {
			if (!compare_range(reference.LineStart(line), reference.LineStart(line + 1)))
				return false;
		}
		return compare_range(reference.Length(), reference.Length());
	}
	for (Sci_Position line = 0; line < reference.MaxLine(); ++line) {
		const Sci_Position start = reference.LineStart(line);
		const Sci_Position end = reference.LineStart(line + 1);
		for (Sci_Position split = start + 1; split < std::min(end, start + 8); ++split) {
			if ((static_cast<unsigned char>(text[split]) & 0xc0) == 0x80)
				continue;
			if (!compare_range(start, split) || !compare_range(split, end))
				return false;
		}
		if (!compare_range(start, end))
			return false;
	}
	return compare_range(reference.Length(), reference.Length());
}

constexpr std::string_view additional =
		"# Empty line and CRLF\r\n"
		"@custom.decorator\r\n"
		"class Example:\r\n"
		"\t    def fn(x):\r\n"
		" \t  ## comment\r\n"
		" \t  pass\r\n"
		" \t  return a.open() + .12e+10 + 0xfeed-1 + 0b1 + 0o60\r\n"
		"x = u'abc' + ur'abc' + b'abc' + rf'{{{1!a}}}' + t'{open}'\r\n"
		"cdef foo(thing):\r\n"
		"cpdef void foo(thing):\r\n"
		"x = obj.classified; y = additional; x = 'unfinished\r\n"
		"f'''before {\r\n"
		"x[0] + f\"{y}\"\r\n"
		"} after'''\r\n"
		"x = \xc3\xa9\xcc\x81 + \xec\x82\xac\xec\x9a\xa9\xec\x9e\x90\r\n"
		"# end without newline";

bool ExerciseAll(std::string_view text, std::string_view label) {
	for (unsigned options = 0; options < 256; ++options) {
		if (!Exercise(text, label, options))
			return false;
	}
	return true;
}

bool UnwindAndReuse() {
	Lexer lexer(lmPython.Create());
	ThrowingDocument failure;
	failure.Set("f'prefix {a + b}'\n");
	try {
		lexer->Lex(0, failure.Length(), 0, &failure);
		return false;
	} catch (const std::runtime_error &exception) {
		if (std::string_view(exception.what()) != "fixture native read failure")
			return false;
	}
	TestDocument document;
	document.Set("f'retry {x}'\n");
	lexer->Lex(0, document.Length(), 0, &document);
	return document.StyleAt(0) == SCE_P_FCHARACTER && document.StyleAt(9) == SCE_P_IDENTIFIER;
}

}

extern "C" bool notex_compare_python_reference(const char *text, size_t length) noexcept {
	try {
		return ExerciseAll(std::string_view(text, length), "fixture");
	} catch (const std::exception &exception) {
		std::fprintf(stderr, "Python native comparison exception: %s\n", exception.what());
		return false;
	}
}

extern "C" bool notex_compare_python_options_reference() noexcept {
	try {
		return ExerciseAll(additional, "properties and indicators") &&
			ExerciseAll("", "empty") &&
			ExerciseAll("name", "last token") &&
			UnwindAndReuse();
	} catch (const std::exception &exception) {
		std::fprintf(stderr, "Python native comparison exception: %s\n", exception.what());
		return false;
	}
}

#if defined(NOTEX_STANDALONE_PYTHON_REFERENCE)
int main(int argc, char *argv[]) {
	if (!notex_compare_python_options_reference())
		return 1;
	unsigned count = 3;
	for (int index = 1; index < argc; ++index) {
		std::ifstream input(argv[index], std::ios::binary);
		if (!input) {
			std::fprintf(stderr, "Could not read %s\n", argv[index]);
			return 1;
		}
		const std::string text{std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
		if (!ExerciseAll(text, std::filesystem::path(argv[index]).filename().string()))
			return 1;
		++count;
	}
	std::printf("PASS Python x64 direct original/ported comparison: %u files or cases, 256 configurations each\n", count);
	return 0;
}
#endif
