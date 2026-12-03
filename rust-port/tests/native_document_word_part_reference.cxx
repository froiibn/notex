// Compare Rust word-part movement against the original Scintilla methods.
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string_view>
#include <vector>

#include "Position.h"
#include "CharacterType.h"
#include "CharClassify.h"

namespace NotexWordPartReference {

using namespace Scintilla::Internal;

struct CharacterExtracted {
	unsigned int character;
	unsigned int widthBytes;
};

using Read = CharacterExtracted (*)(void *, Sci::Position, bool) noexcept;
using Separator = int (*)(void *, unsigned int) noexcept;
extern "C" Sci::Position notex_document_word_part(void *, Read, Separator,
	Sci::Position, Sci::Position, bool) noexcept;

struct Document {
	std::vector<CharacterExtracted> after;
	std::vector<CharacterExtracted> before{{0, 0}};
	std::array<bool, 128> separator{};
	CharacterExtracted CharacterAfter(Sci::Position pos) const noexcept {
		if (pos < 0)
			return {0, 1};
		return pos < LengthNoExcept() ? after[pos] : CharacterExtracted{0, 0};
	}
	CharacterExtracted CharacterBefore(Sci::Position pos) const noexcept {
		return pos > 0 && pos <= LengthNoExcept() ? before[pos] : CharacterExtracted{0, 0};
	}
	Sci::Position LengthNoExcept() const noexcept { return static_cast<Sci::Position>(after.size()); }
	CharacterClass WordCharacterClass(unsigned int character) const noexcept {
		return character < separator.size() && separator[character] ? CharacterClass::word : CharacterClass::punctuation;
	}
	bool IsWordPartSeparator(unsigned int character) const;
	Sci::Position WordPartLeft(Sci::Position position) const;
	Sci::Position WordPartRight(Sci::Position position) const;

	void Push(unsigned int character, unsigned int width = 1) {
		after.push_back({character, width});
		for (unsigned int byte = 1; byte < width; ++byte) {
			after.push_back({0xfffd, 1});
			before.push_back({0xfffd, 1});
		}
		before.push_back({character, width});
	}
};

#include "notex_reference_document_word_part.inc"

CharacterExtracted ReadChar(void *context, Sci::Position pos, bool before) noexcept {
	const auto &document = *static_cast<const Document *>(context);
	return before ? document.CharacterBefore(pos) : document.CharacterAfter(pos);
}

int IsSeparator(void *context, unsigned int character) noexcept {
	return static_cast<const Document *>(context)->IsWordPartSeparator(character);
}

int StopSeparator(void *, unsigned int) noexcept {
	return -1;
}

bool CompareAll() {
	Document stop{};
	stop.Push('_');
	if (notex_document_word_part(&stop, ReadChar, StopSeparator, 0, 1, true) != 0)
		return false;

	uint32_t random = 0x5efbc1a7;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	constexpr std::string_view sampleText = "HTTPServerID42__camelCase--snake_case.$x \t\v\f\r\n";
	for (size_t sample = 0; sample < 512; ++sample) {
		Document document{};
		if (sample != 0) {
			for (const unsigned char character : sampleText)
				document.Push(character);
			for (size_t i = 0; i < sample % 127; ++i) {
				if (i % 5 == 0) {
					const unsigned int nonAscii[] = {0x7f, 0xc9, 0x3bb, 0x4e2d, 0x1f469, 0x8182, 0xfffd};
					const auto character = nonAscii[next() % std::size(nonAscii)];
					const auto width = 1 + next() % 4;
					document.Push(character, width);
				} else {
					document.Push(next() % 128);
				}
			}
		}
		const Sci::Position length = document.LengthNoExcept();
		for (size_t mode = 0; mode < 4; ++mode) {
			for (size_t i = 0; i < document.separator.size(); ++i) {
				document.separator[i] = mode == 0 ? i == '_' : mode == 1 ? false :
					mode == 2 ? IsPunctuation(static_cast<int>(i)) : next() % 3 == 0;
			}
			for (size_t query = 0; query < 64; ++query) {
				const Sci::Position position = query == 0 ? 0 : query == 1 ? length :
					query == 2 ? -1 : query == 3 ? length + 2 :
					static_cast<Sci::Position>(next() % (length + 3)) - 1;
				for (const bool right : {false, true}) {
					const auto expected = right ? document.WordPartRight(position) : document.WordPartLeft(position);
					const auto actual = notex_document_word_part(&document, ReadChar, IsSeparator, position, length, right);
					if (expected != actual) {
						std::fprintf(stderr, "Word part differs sample=%zu mode=%zu query=%zu direction=%d\n",
							sample, mode, query, right);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_word_part_reference() {
	return NotexWordPartReference::CompareAll();
}
