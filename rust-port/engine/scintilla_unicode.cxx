// Preserves Scintilla's C++ UTF conversion ABI for the Rust implementation.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstdint>
#include <limits>
#include <stdexcept>
#include <string>
#include <string_view>

#include "UniConversion.h"

static_assert(sizeof(wchar_t) == sizeof(uint16_t));
static_assert(sizeof(unsigned int) == sizeof(uint32_t));

extern "C" {
int notex_scintilla_classify_utf8(const unsigned char *text, size_t length) noexcept;
uint32_t notex_scintilla_unicode_from_utf8(const char *text, size_t length) noexcept;
bool notex_scintilla_valid_utf8(const char *text, size_t length) noexcept;
size_t notex_scintilla_fixed_utf8_length(const char *text, size_t length) noexcept;
void notex_scintilla_fix_utf8(const char *text, size_t length, char *dest, size_t capacity) noexcept;
size_t notex_scintilla_utf8_length(const wchar_t *text, size_t length) noexcept;
size_t notex_scintilla_utf8_position(const char *text, size_t length, size_t target) noexcept;
void notex_scintilla_utf8_from_utf16(const wchar_t *text, size_t length, char *dest, size_t capacity) noexcept;
void notex_scintilla_utf8_from_utf32(int value, char *dest) noexcept;
size_t notex_scintilla_utf16_length(const char *text, size_t length) noexcept;
size_t notex_scintilla_utf32_length(const char *text, size_t length) noexcept;
size_t notex_scintilla_utf16_from_utf8(const char *text, size_t length, wchar_t *dest, size_t capacity) noexcept;
size_t notex_scintilla_utf32_from_utf8(const char *text, size_t length, unsigned int *dest, size_t capacity) noexcept;
uint32_t notex_scintilla_utf16_from_utf32(uint32_t value, wchar_t *dest) noexcept;
}

namespace Scintilla::Internal {

size_t UTF8Length(std::wstring_view text) noexcept {
	return notex_scintilla_utf8_length(text.data(), text.size());
}

size_t UTF8PositionFromUTF16Position(std::string_view text, size_t target) noexcept {
	return notex_scintilla_utf8_position(text.data(), text.size(), target);
}

void UTF8FromUTF16(std::wstring_view text, char *dest, size_t capacity) noexcept {
	notex_scintilla_utf8_from_utf16(text.data(), text.size(), dest, capacity);
}

void UTF8FromUTF32Character(int value, char *dest) noexcept {
	notex_scintilla_utf8_from_utf32(value, dest);
}

size_t UTF16Length(std::string_view text) noexcept {
	return notex_scintilla_utf16_length(text.data(), text.size());
}

size_t UTF16FromUTF8(std::string_view text, wchar_t *dest, size_t capacity) {
	const auto written = notex_scintilla_utf16_from_utf8(text.data(), text.size(), dest, capacity);
	if (written == std::numeric_limits<size_t>::max())
		throw std::runtime_error("UTF16FromUTF8: attempted write beyond end");
	return written;
}

size_t UTF32Length(std::string_view text) noexcept {
	return notex_scintilla_utf32_length(text.data(), text.size());
}

size_t UTF32FromUTF8(std::string_view text, unsigned int *dest, size_t capacity) {
	const auto written = notex_scintilla_utf32_from_utf8(text.data(), text.size(), dest, capacity);
	if (written == std::numeric_limits<size_t>::max())
		throw std::runtime_error("UTF32FromUTF8: attempted write beyond end");
	return written;
}

std::wstring WStringFromUTF8(std::string_view text) {
	std::wstring result(UTF16Length(text), L'\0');
	UTF16FromUTF8(text, result.data(), result.size());
	return result;
}

unsigned int UTF16FromUTF32Character(unsigned int value, wchar_t *dest) noexcept {
	return notex_scintilla_utf16_from_utf32(value, dest);
}

int UnicodeFromUTF8(std::string_view text) noexcept {
	return notex_scintilla_unicode_from_utf8(text.data(), text.size());
}

// Header-inlined C++ callers retain the original table symbol and data layout.
const unsigned char UTF8BytesOfLead[256] = {
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
	1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
	2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
	3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
	4, 4, 4, 4, 4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
};

int UTF8Classify(const unsigned char *text, size_t length) noexcept {
	// The legacy overload reads the first byte even with zero remaining bytes.
	if (!length && text && *text < firstNonASCII)
		return 1;
	return notex_scintilla_classify_utf8(text, length);
}

int UTF8Classify(const char *text, size_t length) noexcept {
	return UTF8Classify(reinterpret_cast<const unsigned char *>(text), length);
}

int UTF8DrawBytes(const char *text, size_t length) noexcept {
	const int classification = UTF8Classify(text, length);
	return classification & UTF8MaskInvalid ? 1 : classification & UTF8MaskWidth;
}

bool UTF8IsValid(std::string_view text) noexcept {
	return notex_scintilla_valid_utf8(text.data(), text.size());
}

std::string FixInvalidUTF8(const std::string &text) {
	std::string result(notex_scintilla_fixed_utf8_length(text.data(), text.size()), '\0');
	notex_scintilla_fix_utf8(text.data(), text.size(), result.data(), result.size());
	return result;
}

}
