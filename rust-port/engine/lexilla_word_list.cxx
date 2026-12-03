// ABI-only WordList adapter. Rust owns parsing, storage and all lookup modes.
#include <cstddef>
#include <string_view>
#include "WordList.h"
extern "C" {
void *notex_wordlist_new(const char *, bool, bool);
void notex_wordlist_drop(void *) noexcept;
bool notex_wordlist_equal(const void *, const void *) noexcept;
char **notex_wordlist_bind(void *, size_t *, int *) noexcept;
bool notex_wordlist_contains(const void *, const char *) noexcept;
bool notex_wordlist_contains_view(const void *, const char *, size_t) noexcept;
bool notex_wordlist_abbreviated(const void *, const char *, unsigned char) noexcept;
bool notex_wordlist_abridged(const void *, const char *, unsigned char) noexcept;
}
namespace Lexilla {
WordList::WordList(bool lineEnds) noexcept : words(nullptr), list(nullptr), len(0), onlyLineEnds(lineEnds) { starts[0] = -1; }
WordList::~WordList() { Clear(); }
WordList::operator bool() const noexcept { return len != 0; }
bool WordList::operator!=(const WordList &other) const noexcept { return !notex_wordlist_equal(list, other.list); }
int WordList::Length() const noexcept { return static_cast<int>(len); }
void WordList::Clear() noexcept { notex_wordlist_drop(list); list = nullptr; words = nullptr; len = 0; }
bool WordList::Set(const char *source, bool lowerCase) {
    void *candidate = notex_wordlist_new(source, lowerCase, onlyLineEnds);
    if (notex_wordlist_equal(list, candidate)) { notex_wordlist_drop(candidate); return false; }
    Clear();
    list = static_cast<char *>(candidate);
    words = notex_wordlist_bind(candidate, &len, starts);
    return true;
}
bool WordList::InList(const char *value) const noexcept { return notex_wordlist_contains(list, value); }
bool WordList::InList(std::string_view value) const noexcept { return notex_wordlist_contains_view(list, value.data(), value.size()); }
bool WordList::InListAbbreviated(const char *value, const char marker) const noexcept { return notex_wordlist_abbreviated(list, value, static_cast<unsigned char>(marker)); }
bool WordList::InListAbridged(const char *value, const char marker) const noexcept { return notex_wordlist_abridged(list, value, static_cast<unsigned char>(marker)); }
const char *WordList::WordAt(int index) const noexcept { return words[index]; }
}
