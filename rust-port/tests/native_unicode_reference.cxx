// Compare the Rust-backed native conversion ABI against the vendored Scintilla code.

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "UniConversion.h"
#undef UNICONVERSION_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

template<typename Unit, typename PortConvert, typename OriginalConvert>
bool SameOutput(std::string_view text, size_t capacity, PortConvert port, OriginalConvert original) {
	const auto run = [&](auto convert) {
		std::vector<Unit> units(capacity + 2, static_cast<Unit>(0x7777));
		std::string status;
		try {
			status = std::to_string(convert(text, units.data(), capacity));
		} catch (const std::runtime_error &error) {
			status = error.what();
		}
		return std::pair{std::move(status), std::move(units)};
	};
	return run(port) == run(original);
}

bool CheckBytes(const std::string &text) {
	if (Port::UTF8IsValid(text) != Original::UTF8IsValid(text) ||
	    Port::FixInvalidUTF8(text) != Original::FixInvalidUTF8(text) ||
	    Port::UTF16Length(text) != Original::UTF16Length(text) ||
	    Port::UTF32Length(text) != Original::UTF32Length(text) ||
	    Port::WStringFromUTF8(text) != Original::WStringFromUTF8(text))
		return false;
	for (size_t pos = 0; pos <= text.size(); ++pos) {
		const std::string_view rest = std::string_view(text).substr(pos);
		if (Port::UTF8PositionFromUTF16Position(text, pos) != Original::UTF8PositionFromUTF16Position(text, pos) ||
		    Port::UnicodeFromUTF8(rest) != Original::UnicodeFromUTF8(rest) ||
		    Port::UTF8Classify(rest) != Original::UTF8Classify(rest) ||
		    Port::UTF8DrawBytes(rest.data(), rest.size()) != Original::UTF8DrawBytes(rest.data(), rest.size()))
			return false;
	}
	for (size_t capacity = 0; capacity <= std::min<size_t>(text.size() + 2, 9); ++capacity) {
		if (!SameOutput<wchar_t>(text, capacity, Port::UTF16FromUTF8, Original::UTF16FromUTF8) ||
		    !SameOutput<unsigned int>(text, capacity, Port::UTF32FromUTF8, Original::UTF32FromUTF8))
			return false;
	}
	return true;
}

bool CheckWide(const std::wstring &text) {
	const size_t length = Original::UTF8Length(text);
	if (Port::UTF8Length(text) != length)
		return false;
	for (size_t capacity : {size_t(0), length, length + 2}) {
		std::string before(length + 4, 'x');
		std::string after = before;
		Original::UTF8FromUTF16(text, before.data(), capacity);
		Port::UTF8FromUTF16(text, after.data(), capacity);
		if (before != after)
			return false;
	}
	return true;
}

bool CheckScalar(unsigned int value) {
	std::array<wchar_t, 3> wideOriginal{0, 0, 1};
	auto widePort = wideOriginal;
	std::array<char, 5> utf8Original{};
	auto utf8Port = utf8Original;
	const auto scalar = static_cast<int>(value);
	Original::UTF8FromUTF32Character(scalar, utf8Original.data());
	Port::UTF8FromUTF32Character(scalar, utf8Port.data());
	return utf8Original == utf8Port &&
	       Original::UTF16FromUTF32Character(value, wideOriginal.data()) ==
		   Port::UTF16FromUTF32Character(value, widePort.data()) &&
	       wideOriginal == widePort &&
	       Port::UTF8Classify(utf8Original.data(), 4) == Original::UTF8Classify(utf8Original.data(), 4);
}

bool Run() {
	if (!std::equal(std::begin(Original::UTF8BytesOfLead), std::end(Original::UTF8BytesOfLead),
			std::begin(Port::UTF8BytesOfLead)))
		return false;
	for (unsigned int value = 0; value <= 0x110000; ++value) {
		if (!CheckScalar(value))
			return false;
	}
	for (unsigned int value : {0x7fffffffU, 0xffffffffU, 0xfedc1234U}) {
		if (!CheckScalar(value))
			return false;
	}
	for (int first = 0; first < 256; ++first) {
		for (int second = 0; second < 256; ++second) {
			for (const auto tail : {std::array<unsigned char, 2>{0xbf, 0xbe},
						std::array<unsigned char, 2>{0xbf, 0xbf},
						std::array<unsigned char, 2>{0x90, 0x80},
						std::array<unsigned char, 2>{0x80, 0xff}}) {
				const unsigned char bytes[] = {static_cast<unsigned char>(first),
					static_cast<unsigned char>(second), tail[0], tail[1]};
				for (size_t length = 0; length <= 4; ++length) {
					if (Port::UTF8Classify(bytes, length) != Original::UTF8Classify(bytes, length))
						return false;
				}
			}
		}
	}
	for (const std::string &text : {
		std::string(), std::string("A\0Z", 3), std::string("\xe2\x82"), std::string("\xc2"),
		std::string("\xf0\x9f\x8d"), std::string("\xed\xa0\x80\xef\xbf\xbe\xef\xb7\x9a"),
		std::string("\xc2\x85\xe2\x80\xa8\xe2\x80\xa9\xf0\x90\x90\x80\xef\xbf\xbd"),
		std::string("\xf4\x9f\xbf\xbf\xf0\x8f\xbf\xbe\xf4\xaf\xbf\xbe")}) {
		if (!CheckBytes(text))
			return false;
	}
	uint32_t random = 0x63ba0da1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 2048; ++sample) {
		std::string text(next() % 48, '\0');
		for (char &byte : text)
			byte = static_cast<char>(next());
		std::wstring wide(next() % 48, L'\0');
		for (wchar_t &unit : wide)
			unit = static_cast<wchar_t>(next());
		// The original increments past a final surrogate before reading its partner.
		// Keep the sentinel inside the view so checked C++ builds can compare it.
		wide.push_back(L'\0');
		if (!CheckBytes(text) || !CheckWide(wide))
			return false;
	}
	return CheckWide(std::wstring(L"A\0Z", 3)) &&
	       CheckWide(std::wstring{0xd801, 0}) && CheckWide(std::wstring{0xdc02, L'Q'}) &&
	       CheckWide(std::wstring{0xd834, 0xdd1e, 0xffff});
}

}

extern "C" bool notex_compare_unicode_reference() noexcept {
	try {
		return Run();
	} catch (...) {
		return false;
	}
}
