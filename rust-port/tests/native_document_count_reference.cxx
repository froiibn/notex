// Compare the Rust document counts and its chunking with original Scintilla.

#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>

#include "../engine/scintilla_document_count.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

namespace NotexDocumentCountReference {

using namespace ::NotexReferenceScintilla::Internal;
constexpr int CpUtf8 = 65001;
using CharBytes = std::array<unsigned char, UTF8MaxBytes>;

struct CellBuffer {
	std::string_view bytes;
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(bytes.size()); }
	unsigned char UCharAt(Sci::Position pos) const noexcept {
		return pos >= 0 && pos < Length() ? static_cast<unsigned char>(bytes[pos]) : 0;
	}
	char CharAt(Sci::Position pos) const noexcept { return static_cast<char>(UCharAt(pos)); }
	void GetCharRange(char *dest, Sci::Position start, Sci::Position length) const noexcept {
		std::memcpy(dest, bytes.data() + start, length);
	}
};

struct Document {
	CellBuffer cb;
	int dbcsCodePage;
	Sci::Position LengthNoExcept() const noexcept { return cb.Length(); }
	bool IsCrLf(Sci::Position pos) const noexcept { return cb.CharAt(pos) == '\r' && cb.CharAt(pos + 1) == '\n'; }
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	bool IsDBCSDualByteAt(Sci::Position pos) const noexcept {
		return IsDBCSLeadByteNoExcept(cb.CharAt(pos)) && DBCSIsTrailByte(dbcsCodePage, cb.CharAt(pos + 1));
	}
	bool InGoodUTF8(Sci::Position pos, Sci::Position &start, Sci::Position &end) const noexcept;
	Sci::Position MovePositionOutsideChar(Sci::Position pos, Sci::Position moveDir, bool checkLineEnd) const noexcept;
	Sci::Position NextPosition(Sci::Position pos, int moveDir) const noexcept;
	Sci::Position CountCharacters(Sci::Position startPos, Sci::Position endPos) const noexcept;
	Sci::Position CountUTF16(Sci::Position startPos, Sci::Position endPos) const noexcept;
};

#include "notex_reference_document_count.inc"

}

namespace {

bool Compare() {
	constexpr int pages[] = {0, 65001, 932, 936, 949, 950, 1361, 1252};
	constexpr std::string_view utf = "A\xce\xbb\xe6\xbc\xa2\xf0\x9f\x91\x8b\xef\xbf\xbf\xed\xa0\x80\r\n";
	constexpr std::string_view dbcs = "\x82\xa0\x95\x5c\x81\x40\x84\x61\x80\xa0\x82\x81\x20\r\n";
	uint32_t random = 0x3756bf91;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : pages) {
		for (int sample = 0; sample < 128; ++sample) {
			std::string bytes;
			if (sample > 0) {
				bytes.assign(4089 + sample % 11, 'x');
				const auto sequence = page == 65001 ? utf : dbcs;
				bytes += sequence;
				if (sample % 3 != 0) {
					for (int repeat = 0; repeat < 260; ++repeat) {
						bytes += static_cast<char>(next());
						bytes += sequence;
					}
				}
				bytes += '\0';
				bytes += "\xf0\x9f";
			}
			const NotexDocumentCountReference::Document document{{bytes}, page};
			const Sci::Position length = document.LengthNoExcept();
			const auto position = [&] { return static_cast<Sci::Position>(next() % (length + 3)) - 1; };
			for (int range = 0; range < 16; ++range) {
				const Sci::Position start = range < 8 ? range - 1 : position();
				const Sci::Position end = range == 0 ? length + 1 : range < 8 ? 4092 + range : position();
				const Sci::Position alignedStart = document.MovePositionOutsideChar(start, 1, false);
				const Sci::Position alignedEnd = document.MovePositionOutsideChar(end, -1, false);
				for (const bool utf16 : {false, true}) {
					const Sci::Position expected = utf16 ? document.CountUTF16(start, end) : document.CountCharacters(start, end);
					const Sci::Position actual = NotexDocumentCount::Count(document.cb, page, alignedStart, alignedEnd, length, utf16);
					if (actual != expected) {
						std::fprintf(stderr, "Document count page=%d sample=%d range=%d UTF16=%d: %lld != %lld\n",
							page, sample, range, utf16, static_cast<long long>(actual), static_cast<long long>(expected));
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_count_reference() {
	return Compare();
}
