// Compare Rust clipboard text line-ending conversion with the vendored implementation.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>

#include "ScintillaTypes.h"

extern "C" size_t notex_document_transform_eol(const char *input, size_t length, int mode, char *output) noexcept;

namespace NotexDocumentEolReference {

using Scintilla::EndOfLine;

struct Document {
	static std::string TransformLineEnds(std::string_view text, EndOfLine mode);
	static std::string TransformLineEnds(const char *text, size_t length, EndOfLine mode);
};

#include "notex_reference_document_eol.inc"

}

namespace {

bool Compare() {
	uint32_t random = 0xf3e64d12;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 4096; ++sample) {
		std::string bytes;
		if (sample % 128 == 127) {
			bytes = std::string(sample * 3, 'z') + "\r\n\r\r\n\n\r";
		} else {
			for (size_t index = 0; index < sample % 97; ++index) {
				constexpr char alphabet[] = {'\r', '\n', '\r', '\n', '\t', 'x', '\0', '\xff', '\x80'};
				const auto value = next();
				bytes += index % 4 == 0 ? static_cast<char>(value) : alphabet[value % sizeof(alphabet)];
			}
		}
		for (const int mode : {0, 1, 2, 37}) {
			const auto expected = NotexDocumentEolReference::Document::TransformLineEnds(bytes,
				static_cast<Scintilla::EndOfLine>(mode));
			const auto length = notex_document_transform_eol(bytes.data(), bytes.size(), mode, nullptr);
			std::string actual(length + 2, '\xff');
			const auto written = notex_document_transform_eol(bytes.data(), bytes.size(), mode, actual.data() + 1);
			if (length != expected.size() || written != length || actual.front() != '\xff' || actual.back() != '\xff' ||
				std::string_view(actual).substr(1, length) != expected) {
				std::fprintf(stderr, "Clipboard line endings differed on sample %zu, mode %d\n", sample, mode);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_eol_reference() {
	return Compare();
}
