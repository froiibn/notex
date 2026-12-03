// Compare the Rust decoder with original document and lexer-facing byte reads.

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

struct DecodedCharacter {
	uint32_t value;
	uint32_t width;
};

extern "C" DecodedCharacter notex_document_decode(int page, const unsigned char *bytes,
	size_t length, bool singletonInvalid) noexcept;

namespace NotexDocumentDecodeReference {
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

struct CellBuffer {
	std::string_view bytes;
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
	int LenChar(Sci::Position pos) const noexcept;
	CharacterExtracted CharacterAfter(Sci::Position position) const noexcept;
	int SCI_METHOD GetCharacterAndWidth(Sci_Position position, Sci_Position *pWidth) const;
};

}

using namespace Scintilla::Internal;
using namespace ::NotexReferenceScintilla::Internal;
#include "notex_reference_document_decode.inc"
}

namespace {
namespace Reference = NotexDocumentDecodeReference::Scintilla::Internal;

bool Compare() {
	constexpr int pages[] = {0, 65001, 932, 936, 949, 950, 1361, 1252};
	uint32_t random = 0x84d6ce55;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : pages) {
		for (int sample = 0; sample < 400; ++sample) {
			std::string bytes = "\r\nA\xce\xbb\xf0\x9f\x91\x8b\xef\xbf\xbf\xed\xa0\x80\x82\xa0\x80";
			for (int byte = 0; byte < 18; ++byte)
				bytes += static_cast<char>(next());
			if (sample % 2 != 0)
				bytes += "\xf0\x9f";
			const Reference::Document document{{bytes}, page};
			for (int item = 0; item < 16; ++item) {
				const Sci::Position length = document.LengthNoExcept();
				const Sci::Position pos = item == 0 ? -1 : item == 1 ? length : item == 2 ? length - 1 :
					static_cast<Sci::Position>(next() % static_cast<uint32_t>(length));
				const unsigned char lead = document.cb.UCharAt(pos);
				const size_t count = page == Reference::CpUtf8 ? Reference::UTF8BytesOfLead[lead] : 2;
				Reference::CharBytes sampleBytes{lead};
				for (size_t index = 1; index < count; ++index)
					sampleBytes[index] = document.cb.UCharAt(pos + static_cast<Sci::Position>(index));
				const auto decoded = notex_document_decode(page, sampleBytes.data(), count, false);
				const auto lexer = notex_document_decode(page, sampleBytes.data(), count, true);
				const auto visual = pos >= length ? DecodedCharacter{0xfffd, 0} : decoded;
				const auto expected = document.CharacterAfter(pos);
				const int width = pos < 0 || pos >= length ? 1 : document.IsCrLf(pos) ? 2 : static_cast<int>(decoded.width);
				Sci_Position lexerWidth = 0;
				const int lexerValue = document.GetCharacterAndWidth(pos, &lexerWidth);
				if (visual.value != expected.character || visual.width != expected.widthBytes || width != document.LenChar(pos) ||
					lexer.value != static_cast<uint32_t>(lexerValue) || lexer.width != static_cast<uint32_t>(lexerWidth) ||
					lexerValue != document.GetCharacterAndWidth(pos, nullptr)) {
					std::fprintf(stderr, "Document decoder page %d, sample %d, offset %td\n", page, sample, pos);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_decode_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
