// Compare document segment choices with original Scintilla source and Unicode tables.

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/CharacterType.h"
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/CharacterCategoryMap.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

extern "C" {
size_t notex_document_discard_combined(const char *text, size_t length) noexcept;
size_t notex_document_safe_segment(const char *text, size_t length, int codePage) noexcept;
}

namespace NotexDocumentSegmentsReference {
namespace Scintilla::Internal {

using namespace ::NotexReferenceScintilla::Internal;

constexpr int CpUtf8 = 65001;
enum class CharacterClass { space, punctuation, word };

struct CharacterExtracted {
	unsigned int character;
	unsigned int widthBytes;
};

constexpr CharacterExtracted characterEmpty{0xfffd, 0};
constexpr CharacterExtracted characterBadByte{0xfffd, 1};

bool DiscardLastCombinedCharacter(std::string_view &text) noexcept;

struct Document {
	int dbcsCodePage;
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	size_t SafeSegment(std::string_view text) const noexcept;
};

}

using namespace Scintilla::Internal;
using namespace ::NotexReferenceScintilla::Internal;
#include "notex_reference_document_segments.inc"
}

namespace {

namespace Reference = NotexDocumentSegmentsReference::Scintilla::Internal;

bool Compare() {
	using namespace std::literals;
	constexpr std::string_view utf8[] = {"!", "a", "0", "_", "\xce\xbb", "\xcc\x81", "\xe2\x80\x8d",
		"\xf0\x9f\x91\x8b", "\xf0\x9f\x8f\xbd", "\xe2\x80\xa8", "\xe3\x80\x80", "\xef\xb7\x90",
		"\xef\xbf\xbf", "\xed\xa0\x80", "\xf4\x8f\xbf\xbe", "\xff", "\x80", "\x20", "\0"sv};
	constexpr int pages[] = {0, 65001, 932, 936, 949, 950, 1361, 1252};
	uint32_t random = 0x9364eaf5;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : pages) {
		const Reference::Document document{page};
		for (int sample = 0; sample < 200; ++sample) {
			std::string bytes = "initialASCII";
			for (int atom = 0; atom < 100; ++atom) {
				if (page == Reference::CpUtf8 || sample % 3 == 0) {
					bytes += utf8[next() % std::size(utf8)];
				} else {
					bytes += static_cast<char>(next());
				}
			}
			for (int cut = 0; cut < 8; ++cut) {
				const size_t length = 5 + next() % (bytes.size() - 4);
				const std::string_view text(bytes.data(), length);
				auto shortened = text;
				const bool discarded = Reference::DiscardLastCombinedCharacter(shortened);
				const auto portCombined = notex_document_discard_combined(text.data(), text.size());
				const auto combined = discarded ? shortened.size() : static_cast<size_t>(-1);
				const auto original = document.SafeSegment(text);
				const auto port = notex_document_safe_segment(text.data(), text.size(), page);
				if (port != original || portCombined != combined) {
					std::fprintf(stderr, "Document segment page %d, sample %d, cut %d, length %zu\n", page, sample, cut, length);
					return false;
				}
			}
		}
	}
	const std::string malformed(400, static_cast<char>(0x80));
	return notex_document_safe_segment(malformed.data(), malformed.size(), Reference::CpUtf8) == 1 &&
		notex_document_safe_segment(nullptr, 0, Reference::CpUtf8) == 0 &&
		notex_document_discard_combined(nullptr, 0) == static_cast<size_t>(-1);
}

}

extern "C" bool notex_compare_document_segments_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
