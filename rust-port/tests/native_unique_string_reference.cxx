#include <array>
#include <cstdio>
#include <cstring>
#include <memory>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "UniqueString.h"
#undef UNIQUESTRING_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniqueString.h"
#undef Scintilla

extern "C" bool notex_compare_unique_string_reference() {
	namespace Port = Scintilla::Internal;
	namespace Original = NotexReferenceScintilla::Internal;
	static_assert(sizeof(Port::UniqueStringSet) == sizeof(Original::UniqueStringSet));
	Port::UniqueStringSet port;
	Original::UniqueStringSet original;
	if (port.Save(nullptr) || original.Save(nullptr) || Port::UniqueStringCopy(nullptr) || Original::UniqueStringCopy(nullptr)) return false;
	std::vector<std::string> texts{"", "a", "Arial", "arial", "한글 글꼴", std::string("abc\0tail", 8), std::string(8192, 'q')};
	for (int value = 1; value < 256; ++value) texts.emplace_back(3, static_cast<char>(value));
	std::vector<const char *> first, second;
	for (const auto &text : texts) {
		auto copy = Port::UniqueStringCopy(text.c_str());
		auto oldCopy = Original::UniqueStringCopy(text.c_str());
		if (!copy || !oldCopy || std::strcmp(copy.get(), oldCopy.get())) return false;
		first.push_back(port.Save(text.c_str())); second.push_back(original.Save(text.c_str()));
		if (std::strcmp(first.back(), second.back()) || first.back() != port.Save(text.c_str()) || second.back() != original.Save(text.c_str())) return false;
	}
	for (int count = 0; count < 4096; ++count) {
		const auto name = "font" + std::to_string(count);
		if (std::strcmp(port.Save(name.c_str()), original.Save(name.c_str()))) return false;
	}
	for (size_t index = 0; index < texts.size(); ++index) {
		if (first[index] != port.Save(texts[index].c_str()) || second[index] != original.Save(texts[index].c_str())) return false;
	}
	if (std::strcmp(port.Save(first[2] + 1), original.Save(second[2] + 1))) return false;
	auto moved = std::move(port); auto oldMoved = std::move(original);
	if (moved.Save("Arial") != first[2] || oldMoved.Save("Arial") != second[2]) return false;
	moved.Clear(); oldMoved.Clear();
	if (std::strcmp(moved.Save("after clear"), oldMoved.Save("after clear"))) return false;
	std::puts("PASS original UniqueString copy, null/byte strings, interning pointers, aliases, move and clear");
	return true;
}
