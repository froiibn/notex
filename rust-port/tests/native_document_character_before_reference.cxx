// Compare backward byte decoding with the original Scintilla Document.
#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "Sci_Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

namespace NotexDocumentBeforeReference {
namespace Scintilla::Internal {

using namespace ::NotexReferenceScintilla::Internal;
constexpr int CpUtf8 = 65001;
using CharBytes = std::array<unsigned char, UTF8MaxBytes>;

struct CharacterExtracted {
	unsigned int character;
	unsigned int widthBytes;

	constexpr CharacterExtracted(unsigned int value, unsigned int width) noexcept : character(value), widthBytes(width) {}
	CharacterExtracted(const unsigned char *charBytes, size_t widthCharBytes) noexcept;
	static CharacterExtracted DBCS(unsigned char lead, unsigned char trail) noexcept {
		return {(static_cast<unsigned int>(lead) << 8) | trail, 2};
	}
};

constexpr CharacterExtracted characterEmpty(0xfffd, 0);
constexpr CharacterExtracted characterBadByte(0xfffd, 1);

struct CellBuffer {
	std::string_view bytes;
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(bytes.size()); }
	unsigned char UCharAt(Sci::Position pos) const noexcept {
		return pos >= 0 && static_cast<size_t>(pos) < bytes.size() ? static_cast<unsigned char>(bytes[pos]) : 0;
	}
	char CharAt(Sci::Position pos) const noexcept { return static_cast<char>(UCharAt(pos)); }
};

struct Document {
	CellBuffer cb;
	int dbcsCodePage;
	Sci::Position LengthNoExcept() const noexcept { return static_cast<Sci::Position>(cb.bytes.size()); }
	bool IsCrLf(Sci::Position pos) const noexcept { return cb.CharAt(pos) == '\r' && cb.CharAt(pos + 1) == '\n'; }
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	bool IsDBCSTrailByteNoExcept(char byte) const noexcept { return DBCSIsTrailByte(dbcsCodePage, byte); }
	Sci::Position Length() const noexcept { return cb.Length(); }
	bool IsDBCSDualByteAt(Sci::Position pos) const noexcept {
		return IsDBCSLeadByteNoExcept(cb.CharAt(pos)) && IsDBCSTrailByteNoExcept(cb.CharAt(pos + 1));
	}
	bool InGoodUTF8(Sci::Position pos, Sci::Position &start, Sci::Position &end) const noexcept;
	Sci::Position MovePositionOutsideChar(Sci::Position pos, Sci::Position moveDir, bool checkLineEnd) const noexcept;
	Sci::Position NextPosition(Sci::Position pos, int moveDir) const noexcept;
	Sci_Position SCI_METHOD GetRelativePosition(Sci_Position positionStart, Sci_Position characterOffset) const;
	Sci::Position GetRelativePositionUTF16(Sci::Position positionStart, Sci::Position characterOffset) const noexcept;
	CharacterExtracted CharacterBefore(Sci::Position position) const noexcept;
	int LenChar(Sci::Position pos) const noexcept;
	CharacterExtracted CharacterAfter(Sci::Position position) const noexcept;
	int SCI_METHOD GetCharacterAndWidth(Sci_Position position, Sci_Position *pWidth) const;
};

}

using namespace Scintilla::Internal;
using namespace ::NotexReferenceScintilla::Internal;
#include "notex_reference_document_decode.inc"
#include "notex_reference_document_position.inc"
#include "notex_reference_document_character_before.inc"

struct SplitView {
	const char *left;
	size_t leftLength;
	const char *right;
	size_t rightLength;
};

struct Decoded {
	uint32_t value;
	uint32_t width;
};

extern "C" Decoded notex_document_character_before(SplitView, int, Sci::Position) noexcept;

bool Compare() {
	uint32_t random = 0xc51a4d63;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : {0,65001,932,936,949,950,1361,1252}) {
		for (size_t sample = 0; sample < 256; ++sample) {
			std::string bytes;
			if (sample != 0) {
				bytes = "A\r\n\xce\xbb\xf0\x9f\x91\x8b\xef\xbf\xbf\xed\xa0\x80\x82\xa0\x80";
				bytes += '\0';
				if (sample % 11 == 1)
					bytes.append(91, '\x82');
				for (size_t i = 0; i < sample % 37; ++i)
					bytes += static_cast<char>(next());
				bytes += "\xf0\x9f\xe2\x82\x80\x82";
			}
			const Document document{{bytes}, page};
			for (size_t gap = 0; gap < 4; ++gap) {
				const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
				const std::string left = bytes.substr(0, split);
				const std::string right = bytes.substr(split);
				const SplitView view{left.data(), left.size(), right.data(), right.size()};
				for (size_t query = 0; query < 32; ++query) {
					const Sci::Position position = query < 4 ? static_cast<Sci::Position>(query) - 2 :
						query == 4 ? document.Length() : query == 5 ? document.Length() + 3 :
						static_cast<Sci::Position>(next() % (bytes.size() + 7)) - 3;
					const auto expected = document.CharacterBefore(position);
					const auto actual = notex_document_character_before(view, page, position);
					if (expected.character != actual.value || expected.widthBytes != actual.width) {
						std::fprintf(stderr, "Backward decoder page=%d sample=%zu gap=%zu position=%td\n", page, sample, gap, position);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_character_before_reference() {
	return NotexDocumentBeforeReference::Compare();
}
