// Compare word movement, exact native classification traces and selection normalization.
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string_view>
#include <utility>
#include <vector>

#include "Position.h"
#include "CharacterType.h"
#include "CharClassify.h"

namespace NotexWordMovementReference {

using namespace Scintilla::Internal;

struct CharacterExtracted {
	unsigned int character;
	unsigned int widthBytes;
};

struct ClassifiedCharacter {
	int classification;
	unsigned int width;
};

using Read = ClassifiedCharacter (*)(void *, Sci::Position, bool) noexcept;
extern "C" Sci::Position notex_document_word_move(void *, Read, Sci::Position, Sci::Position,
	int, unsigned char, bool) noexcept;

enum class Event { After, Before, Classify, NormalizePosition, NormalizeDirection, NormalizeLineEnd };
using Trace = std::vector<std::pair<Event, Sci::Position>>;

struct Document {
	std::vector<CharacterExtracted> after;
	std::vector<CharacterExtracted> before{{0, 0}};
	std::array<CharacterClass, 128> classes{};
	mutable Trace trace;
	CharacterExtracted CharacterAfter(Sci::Position pos) const {
		trace.emplace_back(Event::After, pos);
		if (pos < 0)
			return {0, 1};
		return pos < LengthNoExcept() ? after[pos] : CharacterExtracted{0, 0};
	}
	CharacterExtracted CharacterBefore(Sci::Position pos) const {
		trace.emplace_back(Event::Before, pos);
		return pos > 0 && pos <= LengthNoExcept() ? before[pos] : CharacterExtracted{0, 1};
	}
	Sci::Position LengthNoExcept() const noexcept { return static_cast<Sci::Position>(after.size()); }
	CharacterClass WordCharacterClass(unsigned int character) const {
		trace.emplace_back(Event::Classify, character);
		return character < classes.size() ? classes[character] : static_cast<CharacterClass>(character % 4);
	}
	Sci::Position MovePositionOutsideChar(Sci::Position pos, int direction, bool checkLineEnd) const {
		trace.emplace_back(Event::NormalizePosition, pos);
		trace.emplace_back(Event::NormalizeDirection, direction);
		trace.emplace_back(Event::NormalizeLineEnd, checkLineEnd);
		return std::clamp<Sci::Position>(pos, 0, LengthNoExcept());
	}
	Sci::Position ExtendWordSelect(Sci::Position position, int direction, bool onlyWord) const;
	Sci::Position NextWordStart(Sci::Position position, int direction) const;
	Sci::Position NextWordEnd(Sci::Position position, int direction) const;

	void Push(unsigned int character, unsigned int width = 1) {
		after.push_back({character, width});
		for (unsigned int byte = 1; byte < width; ++byte) {
			after.push_back({0xfffd, 1});
			before.push_back({0xfffd, 1});
		}
		before.push_back({character, width});
	}
};

#include "notex_reference_document_word_move.inc"

ClassifiedCharacter ReadChar(void *context, Sci::Position pos, bool forward) noexcept {
	const auto &document = *static_cast<const Document *>(context);
	const auto character = forward ? document.CharacterAfter(pos) : document.CharacterBefore(pos);
	return {static_cast<int>(document.WordCharacterClass(character.character)), character.widthBytes};
}

ClassifiedCharacter Stop(void *, Sci::Position, bool) noexcept {
	return {-1, 0};
}

bool CompareAll() {
	if (notex_document_word_move(nullptr, Stop, 3, 5, 1, 1, false) != 3)
		return false;

	uint32_t random = 0x5d72823f;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	static constexpr char sampleBytes[] = "  abc  \t\r\n !42_\0\t word punctuation.+ Unicode";
	constexpr std::string_view sampleText(sampleBytes, sizeof(sampleBytes) - 1);
	for (size_t sample = 0; sample < 384; ++sample) {
		Document original{};
		if (sample != 0) {
			for (const unsigned char character : sampleText)
				original.Push(character);
			for (size_t i = 0; i < sample % 97; ++i) {
				if (i % 6 == 0)
					original.Push(0x80 + next() % 0x1ffff, 1 + next() % 4);
				else
					original.Push(next() % 128);
			}
		}
		const Sci::Position length = original.LengthNoExcept();
		for (size_t table = 0; table < 4; ++table) {
			for (size_t i = 0; i < original.classes.size(); ++i) {
				original.classes[i] = table == 0 ? (IsASpace(i) ? CharacterClass::space : IsPunctuation(i) ?
					CharacterClass::punctuation : CharacterClass::word) : static_cast<CharacterClass>(next() % 4);
			}
			Document migrated = original;
			for (size_t query = 0; query < 48; ++query) {
				const Sci::Position position = query == 0 ? 0 : query == 1 ? length :
					query == 2 ? -1 : query == 3 ? length + 2 :
					static_cast<Sci::Position>(next() % (length + 3)) - 1;
				for (const int direction : {-1, query % 2 == 0 ? 0 : 1}) {
					const bool onlyWord = (query % 2) == 0;
					for (const unsigned char mode : {0, 1, 2}) {
						original.trace.clear();
						migrated.trace.clear();
						const auto expected = mode == 0 ? original.ExtendWordSelect(position, direction, onlyWord) :
							mode == 1 ? original.NextWordStart(position, direction) : original.NextWordEnd(position, direction);
						auto actual = notex_document_word_move(&migrated, ReadChar, position, length, direction, mode, onlyWord);
						if (mode == 0)
							actual = migrated.MovePositionOutsideChar(actual, direction, true);
						if (expected != actual || original.trace != migrated.trace) {
							std::fprintf(stderr, "Word movement differs sample=%zu table=%zu query=%zu direction=%d mode=%d\n",
								sample, table, query, direction, mode);
							return false;
						}
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_word_move_reference() {
	return NotexWordMovementReference::CompareAll();
}
