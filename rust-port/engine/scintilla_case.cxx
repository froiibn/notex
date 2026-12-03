// Preserves the native Unicode case conversion ABI for the Rust implementation.
// Copyright 2013 by Neil Hodgson. See ../../scintilla/License.txt.

#include <string>

#include "CaseConvert.h"

extern "C" {
const char *notex_scintilla_case_convert(int value, int conversion) noexcept;
size_t notex_scintilla_case_convert_string(char *dest, size_t capacity, const char *text, size_t length,
                                          int conversion) noexcept;
}

namespace Scintilla::Internal {

namespace {

class CaseConverter final : public ICaseConverter {
	CaseConversion conversion;
public:
	constexpr explicit CaseConverter(CaseConversion value) noexcept : conversion(value) {}

	size_t CaseConvertString(char *dest, size_t capacity, const char *text, size_t length) override {
		return notex_scintilla_case_convert_string(dest, capacity, text, length, static_cast<int>(conversion));
	}
};

CaseConverter fold(CaseConversion::fold);
CaseConverter upper(CaseConversion::upper);
CaseConverter lower(CaseConversion::lower);

}

ICaseConverter *ConverterFor(CaseConversion conversion) {
	switch (conversion) {
	case CaseConversion::fold: return &fold;
	case CaseConversion::upper: return &upper;
	case CaseConversion::lower: return &lower;
	}
	return nullptr;
}

const char *CaseConvert(int character, CaseConversion conversion) {
	return notex_scintilla_case_convert(character, static_cast<int>(conversion));
}

size_t CaseConvertString(char *dest, size_t capacity, const char *text, size_t length, CaseConversion conversion) {
	return notex_scintilla_case_convert_string(dest, capacity, text, length, static_cast<int>(conversion));
}

std::string CaseConvertString(const std::string &text, CaseConversion conversion) {
	std::string result(text.size() * maxExpansionCaseConversion, '\0');
	const auto written = CaseConvertString(result.data(), result.size(), text.data(), text.size(), conversion);
	result.resize(written);
	return result;
}

}
