// Compare Rust minimal replacement trimming over a split buffer with original Scintilla.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>

#include "Position.h"

struct Trim {
	size_t prefix;
	size_t suffix;
};

extern "C" Trim notex_document_trim_replacement(const char *left, size_t leftLength,
	const char *right, size_t rightLength, const char *replacement, size_t replacementLength,
	Sci::Position start, Sci::Position end) noexcept;

namespace NotexDocumentTrimReference {

struct Range {
	Sci::Position start;
	Sci::Position end;
	bool Empty() const noexcept { return start == end; }
};

struct Document {
	std::string_view bytes;
	char CharAt(Sci::Position position) const noexcept {
		return position >= 0 && static_cast<size_t>(position) < bytes.size() ? bytes[position] : 0;
	}
	void TrimReplacement(std::string_view &text, Range &range) const noexcept;
};

#include "notex_reference_document_trim.inc"

}

namespace {

bool Compare() {
	uint32_t random = 0x56fce902;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string bytes;
		if (sample % 3 == 0)
			bytes.assign(sample * 3, '\0');
		else {
			bytes = "prefix\r\n\xce\xbb\xf0\x9f\x91\x8b";
			for (size_t index = 0; index < sample % 113; ++index)
				bytes += static_cast<char>(next());
			bytes += "suffix";
		}
		const NotexDocumentTrimReference::Document document{bytes};
		for (size_t gap = 0; gap < 17; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
			const std::string left = bytes.substr(0, split);
			const std::string right = bytes.substr(split);
			for (int item = 0; item < 8; ++item) {
				std::string replacement;
				Sci::Position start = 0;
				Sci::Position end = static_cast<Sci::Position>(bytes.size());
				switch (item) {
				case 0: replacement = bytes; break;
				case 1:
					replacement = bytes;
					replacement.replace(split, split < bytes.size() ? 1 : 0, 1, '!');
					break;
				case 2: replacement = bytes + "extra"; break;
				case 3: replacement = "extra" + bytes; break;
				case 4: replacement = "x"; start = end; break;
				case 5:
					if (bytes.size() >= 2) {
						start = 1;
						end -= 1;
						replacement = bytes.substr(1, bytes.size() - 2);
					}
					break;
				case 6: replacement = std::string(24, '\0'); start = end + 2; end = -2; break;
				case 7: replacement = std::string(24, '\0'); start = -3; end += 3; break;
				}
				NotexDocumentTrimReference::Range range{start, end};
				std::string_view expected = replacement;
				document.TrimReplacement(expected, range);
				const Trim actual = notex_document_trim_replacement(left.empty() ? nullptr : left.data(), left.size(),
					right.empty() ? nullptr : right.data(), right.size(), replacement.data(), replacement.size(), start, end);
				if (actual.prefix > replacement.size() || actual.suffix > replacement.size() - actual.prefix ||
					start + static_cast<Sci::Position>(actual.prefix) != range.start ||
					end - static_cast<Sci::Position>(actual.suffix) != range.end ||
					std::string_view(replacement).substr(actual.prefix, replacement.size() - actual.prefix - actual.suffix) != expected) {
					std::fprintf(stderr, "Minimal replacement differed on sample=%zu gap=%zu item=%d\n", sample, gap, item);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_trim_reference() {
	return Compare();
}
