// Compare the native Rust-backed case conversion ABI against vendored Scintilla.

#include <array>
#include <cstdio>
#include <cstdint>
#include <cstring>
#include <string>

#include "CaseConvert.h"
#undef CASECONVERT_H
#define Scintilla NotexReferenceScintilla
#include "CaseConvert.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(const char *before, const char *after) {
	return before && after ? std::strcmp(before, after) == 0 : before == after;
}

bool CheckText(const std::string &text, Port::CaseConversion portMode, Original::CaseConversion originalMode) {
	auto *port = Port::ConverterFor(portMode);
	auto *original = Original::ConverterFor(originalMode);
	if (!port || !original || port != Port::ConverterFor(portMode) ||
	    Port::CaseConvertString(text, portMode) != Original::CaseConvertString(text, originalMode))
		return false;
	for (size_t capacity : {size_t(0), size_t(1), text.size(), text.size() + 1, text.size() * 3 + 1}) {
		std::string before(capacity + 2, '#');
		std::string after = before;
		const size_t expected = original->CaseConvertString(before.data(), capacity, text.data(), text.size());
		const size_t actual = port->CaseConvertString(after.data(), capacity, text.data(), text.size());
		if (actual != expected || before != after)
			return false;
		after.assign(capacity + 2, '#');
		if (Port::CaseConvertString(after.data(), capacity, text.data(), text.size(), portMode) != expected ||
		    after != before)
			return false;
	}
	std::string before = text;
	before.resize(text.size() * 3 + 1);
	std::string after = before;
	const size_t expected = original->CaseConvertString(before.data(), before.size(), before.data(), text.size());
	const size_t actual = port->CaseConvertString(after.data(), after.size(), after.data(), text.size());
	return actual == expected && after == before;
}

bool Run() {
	for (int mode = 0; mode < 3; ++mode) {
		const auto portMode = static_cast<Port::CaseConversion>(mode);
		const auto originalMode = static_cast<Original::CaseConversion>(mode);
		for (int value = -1; value <= 0x110000; ++value) {
			const char *converted = Port::CaseConvert(value, portMode);
			if (!Same(Original::CaseConvert(value, originalMode), converted) ||
			    converted != Port::CaseConvert(value, portMode)) {
				std::fprintf(stderr, "Case conversion %d at U+%04X\n", mode, value);
				return false;
			}
		}
		for (const std::string &text : {std::string(), std::string("a\0Z", 3),
			std::string("Aa \xc3\x9f \xe1\xba\x9e \xc4\xb0 \xef\xac\x83 \xce\x90"),
			std::string("\xf0\x90\x90\x80 \xce\xa3\xcf\x82\xcf\x83 \xe2\x84\xaa"),
			std::string("\xf4\x9f\xbf\xbe \xed\xa0\x80 \xef\xbf\xbe \xf0\x90 \xc3")}) {
			if (!CheckText(text, portMode, originalMode))
				return false;
		}
		uint32_t random = 0x3fa20d9c;
		const auto next = [&]() {
			random = random * 1664525u + 1013904223u;
			return random >> 8;
		};
		for (int sample = 0; sample < 2048; ++sample) {
			std::string text(next() % 63, '\0');
			for (char &ch : text)
				ch = static_cast<char>(next());
			if (!CheckText(text, portMode, originalMode)) {
				std::fprintf(stderr, "Case conversion %d, random sample %d\n", mode, sample);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_case_reference() noexcept {
	try {
		return Run();
	} catch (...) {
		return false;
	}
}
