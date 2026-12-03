// Native allocation/ownership ABI; interning and byte policy live in Rust.
// Original: scintilla/src/UniqueString.cxx, copyright 2017 Neil Hodgson.
#include <cstddef>
#include <limits>
#include <memory>
#include <string_view>
#include <vector>
#include "UniqueString.h"

namespace Scintilla::Internal {
namespace {
extern "C" {
size_t notex_unique_string_size(const char *) noexcept;
void notex_unique_string_copy(const char *, char *, size_t) noexcept;
using ReadString = const char *(*)(const void *, size_t) noexcept;
size_t notex_unique_string_find(const void *, size_t, const char *, ReadString) noexcept;
}
const char *StringAt(const void *opaque, size_t index) noexcept {
	return (*static_cast<const std::vector<UniqueString> *>(opaque))[index].get();
}
}

UniqueString UniqueStringCopy(const char *text) {
	const size_t length = notex_unique_string_size(text);
	if (!length) return {};
	auto allocation = std::make_unique<char[]>(length);
	notex_unique_string_copy(text, allocation.get(), length);
	return UniqueString(allocation.release());
}
UniqueStringSet::UniqueStringSet() = default;
void UniqueStringSet::Clear() noexcept { strings.clear(); }
const char *UniqueStringSet::Save(const char *text) {
	const auto index = notex_unique_string_find(&strings, strings.size(), text, StringAt);
	if (index == std::numeric_limits<size_t>::max() - 1) return nullptr;
	if (index != std::numeric_limits<size_t>::max()) return strings[index].get();
	strings.push_back(UniqueStringCopy(text));
	return strings.back().get();
}
}
