// Compare editor Unicode word classes, dense caching and custom byte tables.
#include <array>
#include <cstddef>
#include <cstdio>
#include <limits>
#include <vector>

#include "CharClassify.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/CharacterCategoryMap.h"
#undef Scintilla

namespace NotexWordClassReference {

using Scintilla::Internal::CharacterClass;
using namespace NotexReferenceScintilla::Internal;

constexpr int CpUtf8 = 65001;
constexpr unsigned int firstNonASCII = 0x80;

struct ByteClasses {
	std::array<CharacterClass, 256> classes;
	CharacterClass GetClass(unsigned char byte) const noexcept { return classes[byte]; }
};

struct Document {
	int dbcsCodePage;
	CharacterCategoryMap charMap;
	ByteClasses charClass;
	CharacterClass WordCharacterClass(unsigned int character) const;
	CharacterClass WordCharacterClassPort(unsigned int character) const;
};

#include "notex_reference_document_word_class.inc"
#include "notex_document_word_class_bridge.inc"

bool Compare(const Document &document, unsigned int character) {
	const auto original = document.WordCharacterClass(character);
	const auto migrated = document.WordCharacterClassPort(character);
	if (original != migrated) {
		std::fprintf(stderr, "Word class differs page=%d character=%u original=%u migrated=%u\n",
			document.dbcsCodePage, character, static_cast<unsigned int>(original), static_cast<unsigned int>(migrated));
		return false;
	}
	return true;
}

bool CompareAll() {
	Document document{};
	for (const auto category : {-1, 30, 31, 100, std::numeric_limits<int>::max()}) {
		if (notex_document_unicode_word_class(category) != 0xff)
			return false;
	}
	for (int cache : {0, 0x100, 0x10000, 0x110000}) {
		document.dbcsCodePage = CpUtf8;
		document.charMap.Optimize(cache);
		for (size_t i = 0; i < document.charClass.classes.size(); ++i)
			document.charClass.classes[i] = static_cast<CharacterClass>((i + (cache >> 8) + (cache >> 16)) % 4);
		for (unsigned int character = 0; character <= 0x110000; ++character) {
			if (!Compare(document, character))
				return false;
		}
		for (unsigned int outside : {0x110001u, 0x7fffffffu, 0x80000000u, 0xfffffff0u, 0xffffffffu}) {
			if (!Compare(document, outside))
				return false;
		}
	}
	for (int page : {0, 932, 936, 949, 950, 1361, 1252}) {
		document.dbcsCodePage = page;
		for (size_t i = 0; i < document.charClass.classes.size(); ++i)
			document.charClass.classes[i] = static_cast<CharacterClass>((i ^ page) % 4);
		for (unsigned int character = 0; character <= 0x103ff; ++character) {
			if (!Compare(document, character))
				return false;
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_word_class_reference() {
	return NotexWordClassReference::CompareAll();
}
