// Original Boost format_all is the independent oracle for the Rust formatter.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <string>
#include <vector>
#include <boost/regex.hpp>
#include "regex_format_bridge.h"

namespace {
template<class Char>
std::basic_string<Char> Units(const std::string &text) {
	std::basic_string<Char> output;
	for (const unsigned char value : text) output.push_back(static_cast<Char>(value));
	return output;
}
template<class Char, class Results>
bool Compare(const Results &match, const std::basic_string<Char> &format) {
	std::basic_string<Char> expected, actual;
	bool nativeFailure = false, rustFailure = false;
	try { expected = match.format(format.c_str(), boost::format_all); } catch (...) { nativeFailure = true; }
	try { actual = NotexRegexFormat(match, format.c_str()); } catch (...) { rustFailure = true; }
	if (nativeFailure != rustFailure || (!nativeFailure && expected != actual)) {
		std::fprintf(stderr,"format %zu-bit mismatch failure=%d/%d format=",sizeof(Char)*8,nativeFailure,rustFailure);
		for (const Char value : format) std::fprintf(stderr,"%04x",static_cast<uint16_t>(value));
		std::fprintf(stderr," expected="); for (const Char value : expected) std::fprintf(stderr,"%04x",static_cast<uint16_t>(value));
		std::fprintf(stderr," actual="); for (const Char value : actual) std::fprintf(stderr,"%04x",static_cast<uint16_t>(value));
		std::fputc('\n',stderr);
		return false;
	}
	return true;
}
template<class Char>
bool Matrix() {
	const std::vector<std::string> formats = {
		"", "literal", "$", "\\", "$&", "$0", "$1/$2/$3/$99/$100", "${1}", "${first}", "$+{first}", "$+{}", "$+{bad", "$+",
		"$MATCH", "${MATCH}", "${^MATCH}", "$PREMATCH", "$POSTMATCH", "$LAST_PAREN_MATCH", "$LAST_SUBMATCH_RESULT", "$^N", "${^N}",
		"${LAST_SUBMATCH_RESULT}", "$`|$'", "$$", "$4294967296", "$2147483648", "${4294967297}", "${2147483648}",
		"\\t\\n\\a\\f\\r\\v\\e", "\\cA\\c?\\c", "\\x41", "\\x{0410}", "\\xG", "\\x", "\\x{}", "\\x{foo}", "\\x{41", "\\x{42}",
		"\\0", "\\0777", "\\08", "\\1\\9\\12", "\\L$1\\E\\U$0\\E", "\\l$0 \\u$0", "\\u\\l$0", "\\L\\u$0$0\\E",
		"(?1yes:no)", "(?2yes:no)", "?{first}yes:no", "(?{missing}yes:no)", "(?{1}yes:no)", "(?{999}yes:no)",
		"a)b", "((x))", "?:yes", "(?1\\Uyes:no)", "(?2yes:\\Uno)", "(?1yes:(?2two:other))", "${^BAD}", "\\x{2147483648}",
		std::string("\\c\xFF",3), std::string("\\U\xE9\\E",5), std::string("a\0b",3), std::string(110,'(')+"x"+std::string(110,')'),
	};
	using String = std::basic_string<Char>;
	using Iterator = typename String::const_iterator;
	const std::vector<std::pair<std::string,std::string>> samples = {
		{"xxab!tail","(?<first>a)(b)?"}, {"xxa!tail","(?<first>a)(b)?"}, {"b","(a)|(b)"}, {"abc","abc"},
		{"abcdef","(?<first>a(b(c)))(d)(?<last>e)"}, {"abc","(?<dup>a)(?<dup>b)(c)"},
	};
	uint32_t random = 0x13579BDF;
	const std::vector<std::string> tokens = {"?","(",")",":","$","\\","x","{","}","0","1","2","9","a","n","U","L","E","MATCH","+","first","^","c"};
	for (const auto &[text,pattern] : samples) {
		const String input = Units<Char>(text), expression = Units<Char>(pattern);
		boost::basic_regex<Char> regex(expression);
		boost::match_results<Iterator> match;
		if (!boost::regex_search(input.cbegin(),input.cend(),match,regex)) return false;
		for (const auto &format : formats) if (!Compare(match,Units<Char>(format))) return false;
		for (int count = 0; count < 20000; ++count) {
			String format;
			random = random * 1664525 + 1013904223;
			const auto length = random % 14;
			for (uint32_t unit = 0; unit < length; ++unit) { random = random * 1664525 + 1013904223; format += Units<Char>(tokens[random % tokens.size()]); }
			if (!Compare(match,format)) return false;
		}
	}
	boost::match_results<Iterator> singular;
	for (const auto &format : formats) if (!Compare(singular,Units<Char>(format))) return false;
	return true;
}
}
extern "C" bool notex_compare_regex_format_reference() {
	if (!Matrix<char>() || !Matrix<wchar_t>()) return false;
	const std::wstring text = L"prefix한글é😀suffix";
	boost::wregex regex(L"(한글)(é)(😀)"); boost::wsmatch match;
	if (!boost::regex_search(text,match,regex)) return false;
	for (const std::wstring format : {L"$1|$2|$3", L"\\U$1$2$3\\E", L"$`|$'", L"(?1참:거짓)", L"\\x{D83D}\\x{DE00}"}) if (!Compare(match,format)) return false;
	std::puts("PASS original Boost format_all replacement: ANSI/UTF16 captures, names, verbs, conditionals, escapes, case modes and 240000 generated templates");
	return true;
}
