// Stream scheduling oracle: the unchanged physical header is the exact adapter
// implementation that preceded the Rust controller. Chunk results use the same
// independently verified Rust counter, isolating stream policy and call order.
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "scintilla_document_count.h"
#define NotexDocumentCount NotexCountStreamOriginal
#include "../engine/scintilla_document_count.h"
#undef NotexDocumentCount

namespace {
using Position = Sci::Position;
struct Buffer {
	std::string_view text;
	Position origin = 0;
	bool virtualAscii = false;
	mutable std::vector<std::pair<Position, Position>> requests;
	void GetCharRange(char *destination, Position position, Position length) const noexcept {
		requests.emplace_back(position, length);
		if (virtualAscii) std::memset(destination, 'a', static_cast<size_t>(length));
		else std::memcpy(destination, text.data() + position - origin, static_cast<size_t>(length));
	}
};
bool Compare(std::string_view text, int page, Position start, Position end, bool utf16, Position origin = 0) {
	Buffer port{text, origin}, original{text, origin};
	const auto length = origin + static_cast<Position>(text.size());
	const auto actual = NotexDocumentCount::Count(port, page, origin + start, origin + end, length, utf16);
	const auto expected = NotexCountStreamOriginal::Count(original, page, origin + start, origin + end, length, utf16);
	if (actual != expected || port.requests != original.requests) {
		std::fprintf(stderr, "Count stream mismatch page=%d start=%lld end=%lld utf16=%d origin=%lld\n", page,
			static_cast<long long>(start), static_cast<long long>(end), utf16, static_cast<long long>(origin));
		return false;
	}
	if ((start >= end || page == 0) && !port.requests.empty()) return false;
	return true;
}
}

extern "C" int notex_compare_document_count_stream_reference() {
	unsigned seed = 0x37acbdf1;
	size_t cases = 0;
	for (int page : {0, 65001, 932, 936, 949, 950, 1361, 1252}) {
		for (int sample = 0; sample < 96; ++sample) {
			std::string text(4088 + sample % 13, 'x');
			for (int repeat = 0; repeat < 400; ++repeat) {
				seed = seed * 1664525U + 1013904223U;
				text += static_cast<char>(seed >> 16);
				text += page == 65001 ? "\xf0\x9f\x91\x8b\xe6\xbc\xa2\xce\xbb" : "\x82\xa0\x81\x40\x84\x61";
			}
			text.append("\0\xf0\x9f", 3);
			for (Position origin : {Position(0), (Position(1) << 33) + 31}) {
				for (Position start : {Position(0), Position(1), Position(4094), Position(text.size())}) {
					for (Position end : {Position(0), Position(4095), Position(4096), Position(4097), Position(text.size())}) {
						for (bool utf16 : {false, true}) {
							if (!Compare(text, page, start, end, utf16, origin)) return 1;
							++cases;
						}
					}
				}
			}
		}
	}
	const Position huge = (Position(1) << 33) + 19;
	for (bool utf16 : {false, true}) {
		Buffer noCall{};
		if (NotexDocumentCount::Count(noCall, 0, 0, huge, huge, utf16) != huge || !noCall.requests.empty()) return 2;
		if (NotexDocumentCount::Count(noCall, 65001, huge, 0, huge, utf16) != 0 || !noCall.requests.empty()) return 3;
	}
#ifdef NOTEX_DOCUMENT_COUNT_STREAM_LARGE_TEST
	// Exercise accumulation past 32 bits with bounded resident storage.
	Buffer port{{}, 0, true}, original{{}, 0, true};
	const auto actual = NotexDocumentCount::Count(port, 65001, 0, huge, huge, false);
	const auto expected = NotexCountStreamOriginal::Count(original, 65001, 0, huge, huge, false);
	if (actual != huge || expected != huge || port.requests != original.requests) return 4;
	std::printf("Count stream >2^33 accumulation passed: %lld bytes, %zu exact requests\n", static_cast<long long>(huge), port.requests.size());
#endif
	std::printf("Document count exact streamed scheduling/range/page/UTF16 sessions passed: %zu\n", cases);
	return 0;
}
#ifdef NOTEX_DOCUMENT_COUNT_STREAM_STANDALONE
extern "C" bool notex_compare_document_count_reference();
int main() {
	if (!notex_compare_document_count_reference()) return 5;
	return notex_compare_document_count_stream_reference();
}
#endif
