// ABI-only adapters. Property storage and string/list algorithms live in Rust.
#include <cstddef>
#include <cassert>
#include <string_view>
#include <initializer_list>
#include "PropSetSimple.h"
#include "CharacterSet.h"
#include "InList.h"

extern "C" {
void *notex_lexilla_properties_new();
void notex_lexilla_properties_drop(void *);
bool notex_lexilla_properties_set(void *, const char *, size_t, const char *, size_t);
const char *notex_lexilla_properties_get(const void *, const char *, size_t);
int notex_lexilla_properties_integer(const void *, const char *, size_t, int);
int notex_lexilla_compare(const char *, const char *) noexcept;
int notex_lexilla_compare_n(const char *, const char *, size_t) noexcept;
bool notex_lexilla_equal(const char *, size_t, const char *, size_t) noexcept;
using Element = const char *(*)(const void *, size_t, size_t *);
bool notex_lexilla_in_list(const char *, size_t, const void *, size_t, Element, bool) noexcept;
}

namespace {
const char *ListElement(const void *elements, size_t index, size_t *length) {
    const auto value = static_cast<const std::string_view *>(elements)[index];
    *length = value.size();
    return value.data();
}
}

namespace Lexilla {
PropSetSimple::PropSetSimple() : impl(notex_lexilla_properties_new()) {}
PropSetSimple::~PropSetSimple() { notex_lexilla_properties_drop(impl); impl = nullptr; }
bool PropSetSimple::Set(std::string_view key, std::string_view value) {
    return notex_lexilla_properties_set(impl, key.data(), key.size(), value.data(), value.size());
}
const char *PropSetSimple::Get(std::string_view key) const {
    return notex_lexilla_properties_get(impl, key.data(), key.size());
}
int PropSetSimple::GetInt(std::string_view key, int defaultValue) const {
    return notex_lexilla_properties_integer(impl, key.data(), key.size(), defaultValue);
}
int CompareCaseInsensitive(const char *a, const char *b) noexcept { return notex_lexilla_compare(a, b); }
int CompareNCaseInsensitive(const char *a, const char *b, size_t count) noexcept { return notex_lexilla_compare_n(a, b, count); }
bool EqualCaseInsensitive(std::string_view a, std::string_view b) noexcept { return notex_lexilla_equal(a.data(), a.size(), b.data(), b.size()); }
bool InList(std::string_view value, std::initializer_list<std::string_view> list) noexcept {
    return notex_lexilla_in_list(value.data(), value.size(), list.begin(), list.size(), ListElement, false);
}
bool InListCaseInsensitive(std::string_view value, std::initializer_list<std::string_view> list) noexcept {
    return notex_lexilla_in_list(value.data(), value.size(), list.begin(), list.size(), ListElement, true);
}
}
