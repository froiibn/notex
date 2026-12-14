// Included before each original lexer of the reference build.
//
// Many of them pass whole characters to the character tests of the C library, which only
// take what fits in a byte. For others the library reads outside its table: what it finds
// depends on the library, and with that of MinGW's older runtime the Modula lexer does not
// end on malformed UTF-8. Here nothing outside a byte is a letter, a digit or a space, as in
// the Rust lexers.

#pragma once

#include <cctype>
#include <string>
#include <locale>

#define NOTEX_CHARACTER_TEST(name) \
	inline int NotexOriginal_##name(int ch) noexcept { return (ch >= 0 && ch <= 0xFF) ? ::name(ch) : 0; } \
	namespace std { using ::NotexOriginal_##name; }

NOTEX_CHARACTER_TEST(isalpha)
NOTEX_CHARACTER_TEST(isalnum)
NOTEX_CHARACTER_TEST(isdigit)
NOTEX_CHARACTER_TEST(isspace)
NOTEX_CHARACTER_TEST(isgraph)
NOTEX_CHARACTER_TEST(ispunct)
NOTEX_CHARACTER_TEST(isupper)
NOTEX_CHARACTER_TEST(islower)
NOTEX_CHARACTER_TEST(isxdigit)

#define isalpha(ch) NotexOriginal_isalpha(ch)
#define isalnum(ch) NotexOriginal_isalnum(ch)
#define isdigit(ch) NotexOriginal_isdigit(ch)
#define isspace(ch) NotexOriginal_isspace(ch)
#define isgraph(ch) NotexOriginal_isgraph(ch)
#define ispunct(ch) NotexOriginal_ispunct(ch)
#define isupper(ch) NotexOriginal_isupper(ch)
#define islower(ch) NotexOriginal_islower(ch)
#define isxdigit(ch) NotexOriginal_isxdigit(ch)
