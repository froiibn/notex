// Compare byte classes and folding through the preserved Scintilla C++ ABI.

#include <array>
#include <cstddef>
#include <cstdio>
#include <string>

#include "CharClassify.h"
#include "CharacterType.h"
#include "CaseFolder.h"
#undef CHARCLASSIFY_H
#undef CHARACTERTYPE_H
#undef CASEFOLDER_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/CharClassify.h"
#include "../../scintilla/src/CharacterType.h"
#include "CaseFolder.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool CompareClasses(const Port::CharClassify &port, const Original::CharClassify &original) {
	for (int value = 0; value < 256; ++value) {
		const auto ch = static_cast<unsigned char>(value);
		if (static_cast<int>(port.GetClass(ch)) != static_cast<int>(original.GetClass(ch)) ||
		    port.IsWord(ch) != original.IsWord(ch))
			return false;
	}
	for (int value = 0; value < 5; ++value) {
		const auto pc = static_cast<Port::CharacterClass>(value);
		const auto oc = static_cast<Original::CharacterClass>(value);
		std::array<unsigned char, 257> before{};
		auto after = before;
		before.fill(0xa5);
		after = before;
		if (port.GetCharsOfClass(pc, nullptr) != original.GetCharsOfClass(oc, nullptr) ||
		    port.GetCharsOfClass(pc, after.data()) != original.GetCharsOfClass(oc, before.data()) ||
		    after != before)
			return false;
	}
	return true;
}

bool CheckClasses() {
	Port::CharClassify port;
	Original::CharClassify original;
	if (!CompareClasses(port, original))
		return false;
	for (bool includeWord : {false, true}) {
		port.SetDefaultCharClasses(includeWord);
		original.SetDefaultCharClasses(includeWord);
		if (!CompareClasses(port, original))
			return false;
		for (int value = 0; value < 256; ++value) {
			const unsigned char chars[] = {static_cast<unsigned char>(value), 0};
			const int category = value % 4;
			port.SetCharClasses(chars, static_cast<Port::CharacterClass>(category));
			original.SetCharClasses(chars, static_cast<Original::CharacterClass>(category));
		}
		port.SetCharClasses(nullptr, Port::CharacterClass::space);
		original.SetCharClasses(nullptr, Original::CharacterClass::space);
		const unsigned char names[] = {'x', 0xfd, 'x', '_', 0, 'y', 0};
		port.SetCharClasses(names, Port::CharacterClass::newLine);
		original.SetCharClasses(names, Original::CharacterClass::newLine);
		if (!CompareClasses(port, original))
			return false;
	}
	return true;
}

template<typename PortFolder, typename OriginalFolder>
bool CompareFolds(PortFolder &port, OriginalFolder &original, const std::string &text) {
	for (size_t capacity : {size_t(0), size_t(1), text.size(), text.size() + 1, text.size() * 3 + 1}) {
		std::string before(capacity + 2, 'X');
		std::string after = before;
		if (port.Fold(after.data(), capacity, text.data(), text.size()) !=
		    original.Fold(before.data(), capacity, text.data(), text.size()) || after != before)
			return false;
	}
	std::string before = text;
	before.resize(text.size() * 3 + 1);
	std::string after = before;
	return port.Fold(after.data(), after.size(), after.data(), text.size()) ==
		original.Fold(before.data(), before.size(), before.data(), text.size()) && before == after;
}

bool CheckFolders() {
	Port::CaseFolderTable portTable;
	Original::CaseFolderTable originalTable;
	Port::CaseFolderUnicode portUnicode;
	Original::CaseFolderUnicode originalUnicode;
	std::string all;
	for (int value = 0; value < 256; ++value) {
		const auto ch = static_cast<char>(value);
		const std::string text(1, ch);
		all += ch;
		if (!CompareFolds(portTable, originalTable, text) || !CompareFolds(portUnicode, originalUnicode, text))
			return false;
		const auto translated = static_cast<char>(255 - value);
		portTable.SetTranslation(ch, translated);
		originalTable.SetTranslation(ch, translated);
		portUnicode.SetTranslation(ch, translated);
		originalUnicode.SetTranslation(ch, translated);
		if (!CompareFolds(portTable, originalTable, text) || !CompareFolds(portUnicode, originalUnicode, text))
			return false;
	}
	if (!CompareFolds(portTable, originalTable, all))
		return false;
	portTable.StandardASCII();
	originalTable.StandardASCII();
	return CompareFolds(portTable, originalTable, all) &&
	       CompareFolds(portUnicode, originalUnicode, all) &&
	       CompareFolds(portUnicode, originalUnicode, "STRASSE \xc3\x9f \xef\xac\x83 \xce\xa3 \xf4\x9f\xbf\xbe") &&
	       CompareFolds(portUnicode, originalUnicode, "") &&
	       CompareFolds(portUnicode, originalUnicode, std::string("\0X", 2));
}

bool CheckComparisons() {
	for (int first = 0; first < 256; ++first) {
		for (int second = 0; second < 256; ++second) {
			const char a[] = {'a', static_cast<char>(first), 'Q', 0};
			const char b[] = {'A', static_cast<char>(second), 'P', 0};
			if (Port::CompareCaseInsensitive(a, b) != Original::CompareCaseInsensitive(a, b))
				return false;
			for (size_t capacity : {0, 1, 2, 3, 4, 5}) {
				if (Port::CompareNCaseInsensitive(a, b, capacity) !=
				    Original::CompareNCaseInsensitive(a, b, capacity))
					return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_byte_reference() noexcept {
	try {
		return CheckClasses() && CheckFolders() && CheckComparisons();
	} catch (...) {
		return false;
	}
}
