// Compare original CellBuffer UTF-8 line-end tests and line index widths with Rust.

#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>

#include "Position.h"
#include "ScintillaTypes.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla

struct Widths {
	Sci::Position base;
	Sci::Position supplementary;
};

extern "C" bool notex_cell_contains_line_end(const char *bytes, size_t length, bool unicode) noexcept;
extern "C" bool notex_cell_utf8_line_end_overlap(unsigned char, unsigned char, unsigned char, unsigned char) noexcept;
extern "C" Widths notex_cell_utf8_index_widths(const char *bytes, size_t length) noexcept;

namespace NotexCellEncodingReference {

using Scintilla::LineEndType;
using namespace NotexReferenceScintilla::Internal;

struct Buffer {
	std::string_view bytes;
	unsigned char ValueAt(Sci::Position pos) const noexcept {
		return pos >= 0 && static_cast<size_t>(pos) < bytes.size() ? static_cast<unsigned char>(bytes[pos]) : 0;
	}
};

struct CellBuffer {
	Buffer substance;
	LineEndType utf8LineEnds;
	bool ContainsLineEnd(const char *s, Sci::Position length) const noexcept;
	bool UTF8LineEndOverlaps(Sci::Position position) const noexcept;
};

#include "notex_reference_cell_encoding.inc"

}

namespace {

bool Compare() {
	using namespace NotexCellEncodingReference;
	constexpr std::string_view special[] = {"\r\n", "\r", "\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9",
		"\xf0\x9f\x91\x8b", "\xef\xbf\xbf", "\xf0\x9f\xbf\xbe", "\xed\xa0\x80", "\xf0\x9f", "\xe2\x80"};
	uint32_t random = 0x9b478c12;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		std::string bytes;
		if (sample % 37 != 0) {
			bytes = std::string(sample % 41, 'x');
			bytes += special[sample % 12];
			for (size_t index = 0; index < sample % 73; ++index)
				bytes += index % 9 ? static_cast<char>(next()) : '\0';
			bytes += special[(sample * 3 + 7) % 12];
		}
		CellBuffer cell{{bytes}, LineEndType::Unicode};
		for (size_t item = 0; item < 32; ++item) {
			const size_t offset = item < 3 ? 0 : next() % (bytes.size() + 1);
			const size_t length = item == 0 ? bytes.size() : item < 3 ? 0 : next() % (bytes.size() - offset + 1);
			const std::string_view range = std::string_view(bytes).substr(offset, length);
			for (const bool unicode : {false, true}) {
				cell.utf8LineEnds = unicode ? LineEndType::Unicode : LineEndType::Default;
				if (notex_cell_contains_line_end(range.data(), range.size(), unicode) !=
					cell.ContainsLineEnd(range.data(), range.size())) {
					std::fprintf(stderr, "Cell line-end detection differed on sample=%zu item=%zu mode=%d\n", sample, item, unicode);
					return false;
				}
			}
			const Sci::Position position = item < 8 ? static_cast<Sci::Position>(sample % 41 + item) - 2 :
				static_cast<Sci::Position>(next() % (bytes.size() + 5)) - 2;
			const auto at = [&](Sci::Position pos) { return cell.substance.ValueAt(pos); };
			if (notex_cell_utf8_line_end_overlap(at(position - 2), at(position - 1), at(position), at(position + 1)) !=
				cell.UTF8LineEndOverlaps(position)) {
				std::fprintf(stderr, "Cell UTF-8 line-end overlap differed on sample=%zu item=%zu\n", sample, item);
				return false;
			}
			const auto widths = notex_cell_utf8_index_widths(range.data(), range.size());
			const auto expected = CountCharacterWidthsUTF8(range);
			if (widths.base != expected.countBasePlane || widths.supplementary != expected.countOtherPlanes) {
				std::fprintf(stderr, "Cell UTF-8 index widths differed on sample=%zu item=%zu\n", sample, item);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_cell_encoding_reference() {
	return Compare();
}
