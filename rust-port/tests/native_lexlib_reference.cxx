// The Rust lexer runtime (src/lexlib) compared with the original Lexilla
// WordList, PropSetSimple and character categories. The Rust side is reached
// through the test shims in native_lexer_reference.rs.
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <array>
#include <string>
#include <string_view>
#include <vector>
#include "WordList.h"
#include "PropSetSimple.h"
#include "CharacterCategory.h"

extern "C" {
void *notex_test_word_list_new(bool onlyLineEnds) noexcept;
void notex_test_word_list_free(void *list) noexcept;
bool notex_test_word_list_set(void *list, const char *text, bool lowerCase) noexcept;
bool notex_test_word_list_empty(const void *list) noexcept;
int notex_test_word_list_length(const void *list) noexcept;
const char *notex_test_word_list_word(const void *list, int index, size_t *length) noexcept;
bool notex_test_word_list_contains(const void *list, const char *text) noexcept;
bool notex_test_word_list_contains_view(const void *list, const char *text, size_t length) noexcept;
bool notex_test_word_list_abbreviated(const void *list, const char *text, char marker) noexcept;
bool notex_test_word_list_abridged(const void *list, const char *text, char marker) noexcept;
bool notex_test_word_list_equal(const void *list, const void *other) noexcept;
void notex_test_word_list_clear(void *list) noexcept;
void *notex_test_properties_new() noexcept;
void notex_test_properties_free(void *properties) noexcept;
bool notex_test_properties_set(void *properties, const char *key, size_t keyLength, const char *value, size_t valueLength) noexcept;
const char *notex_test_properties_get(const void *properties, const char *key, size_t keyLength) noexcept;
int notex_test_properties_integer(const void *properties, const char *key, size_t keyLength, int fallback) noexcept;
int notex_test_category(int character) noexcept;
bool notex_test_xid_start(int character) noexcept;
bool notex_test_xid_continue(int character) noexcept;
}

namespace {
class RustWordList {
    void *list;
public:
    explicit RustWordList(bool onlyLineEnds) : list(notex_test_word_list_new(onlyLineEnds)) {}
    RustWordList(const RustWordList &) = delete;
    RustWordList &operator=(const RustWordList &) = delete;
    ~RustWordList() { notex_test_word_list_free(list); }
    explicit operator bool() const noexcept { return !notex_test_word_list_empty(list); }
    bool operator!=(const RustWordList &other) const noexcept { return !notex_test_word_list_equal(list, other.list); }
    int Length() const noexcept { return notex_test_word_list_length(list); }
    std::string_view WordAt(int n) const noexcept {
        size_t length = 0;
        const char *word = notex_test_word_list_word(list, n, &length);
        return {word, length};
    }
    bool Set(const char *text, bool lowerCase) noexcept { return notex_test_word_list_set(list, text, lowerCase); }
    void Clear() noexcept { notex_test_word_list_clear(list); }
    bool InList(const char *s) const noexcept { return notex_test_word_list_contains(list, s); }
    bool InList(std::string_view s) const noexcept { return notex_test_word_list_contains_view(list, s.data(), s.size()); }
    bool InListAbbreviated(const char *s, char marker) const noexcept { return notex_test_word_list_abbreviated(list, s, marker); }
    bool InListAbridged(const char *s, char marker) const noexcept { return notex_test_word_list_abridged(list, s, marker); }
};

class RustProperties {
    void *properties;
public:
    RustProperties() : properties(notex_test_properties_new()) {}
    RustProperties(const RustProperties &) = delete;
    RustProperties &operator=(const RustProperties &) = delete;
    ~RustProperties() { notex_test_properties_free(properties); }
    bool Set(std::string_view key, std::string_view value) noexcept {
        return notex_test_properties_set(properties, key.data(), key.size(), value.data(), value.size());
    }
    const char *Get(std::string_view key) const noexcept { return notex_test_properties_get(properties, key.data(), key.size()); }
    int GetInt(std::string_view key, int fallback = 0) const noexcept {
        return notex_test_properties_integer(properties, key.data(), key.size(), fallback);
    }
};

bool CheckWords(const RustWordList &port, const Lexilla::WordList &original, const std::vector<std::string> &queries, bool stored) {
    if (static_cast<bool>(port) != static_cast<bool>(original) || port.Length() != original.Length()) return false;
    if (stored) {
        for (int index = 0; index <= port.Length(); ++index) {
            if (port.WordAt(index) != std::string_view(original.WordAt(index))) return false;
        }
    }
    for (const auto &query : queries) {
        if (port.InList(query.c_str()) != original.InList(query.c_str()) ||
            port.InList(std::string_view(query)) != original.InList(std::string_view(query))) return false;
        for (const char marker : {'~', '!', '.'}) {
            if (port.InListAbbreviated(query.c_str(), marker) != original.InListAbbreviated(query.c_str(), marker) ||
                port.InListAbridged(query.c_str(), marker) != original.InListAbridged(query.c_str(), marker)) {
                std::fprintf(stderr, "Keyword mode mismatch query=%s marker=%c\n", query.c_str(), marker);
                return false;
            }
        }
    }
    return true;
}

bool CompareWords() {
    std::vector<std::string> queries = {"", "a", "abc", "A", "alpha", "ALPHA", "beta", "def", "defi", "defin", "define",
        "definer", "GTK_", "GTK_X", "after.:", "after.field:", "after.form.item:", "tail", "field.tail", "~", "^",
        "after.", "a b", "a\tb", "a\vB", "struct", "stru", "struc", "str", "while", "wh", "w",
        "list", "w.front.active", "w.x.active", "w..active", "w.active", "w.x.closed", "book", "bok", "bk",
        "a_frozen", "_frozen", "frozen", "abcz", "abz", "az", "cheese", "\x6b\xc3\xa4\x73\x65", "\xd1\x81\xd1\x8b\xd1\x80",
        std::string("alpha\0beta", 10), std::string(1, '\0'), std::string(1, '\x80'), std::string(1, '\xff')};
    std::vector<std::string> lists = {"", " \t\n\r", "alpha beta ALPHA alpha", "^GTK_", "^", "def~ine a~bc", "after.~: ~.tail",
        "a\vb a\fb", "x~y~z ~prefix~suffix", "\r\n alpha beta\r\na b\n\tAB\r", std::string("alpha\0ignored", 13),
        std::string("z \x80x \xffy", 8), "a!bc after.!: !.tail", "a.bc after..: ..tail", "~ . ! a~ ~a",
        "else stru~ct w~hile \xd1\x81~\xd1\x8b\xd1\x80",
        "list w.~.active bo~k a~z ~_frozen \xd1\x81~\xd1\x80",
        "cheese \x6b\xc3\xa4\x73\x65 \xd1\x81\xd1\x8b\xd1\x80"};
    uint32_t seed = 0x71babaU;
    const std::string alphabet = "abczXYZ_:.~!^123";
    auto random = [&seed]() { seed = seed * 1664525U + 1013904223U; return seed; };
    for (int trial = 0; trial < 256; ++trial) {
        std::string query;
        for (size_t index = 0, length = random() % 12; index < length; ++index) query += alphabet[random() % alphabet.size()];
        queries.push_back(query);
        std::string list;
        for (size_t index = 0, count = random() % 20; index < count; ++index) {
            list += queries[random() % queries.size()];
            list += " \t\r\n"[random() % 4];
        }
        lists.push_back(list);
    }
    for (const bool lineEnds : {false, true}) {
        for (const bool lower : {false, true}) {
            RustWordList port(lineEnds);
            Lexilla::WordList original(lineEnds);
            bool stored = false;
            if (!CheckWords(port, original, queries, stored)) return false;
            for (size_t index = 0; index < lists.size(); ++index) {
                const bool changed = port.Set(lists[index].c_str(), lower);
                if (changed != original.Set(lists[index].c_str(), lower)) return false;
                if (changed) stored = true;
                if (!CheckWords(port, original, queries, stored)) return false;
                if (port.Set(lists[index].c_str(), lower) || original.Set(lists[index].c_str(), lower)) return false;
                RustWordList other(!lineEnds);
                Lexilla::WordList originalOther(!lineEnds);
                other.Set(lists[(index + 1) % lists.size()].c_str(), lower);
                originalOther.Set(lists[(index + 1) % lists.size()].c_str(), lower);
                if ((port != other) != (original != originalOther) || (other != port) != (originalOther != original)) return false;
                if (index % 7 == 0) {
                    port.Clear(); original.Clear(); stored = false;
                    if (!CheckWords(port, original, queries, stored)) return false;
                }
            }
        }
    }
    return true;
}

bool CompareProperties() {
    RustProperties port;
    Lexilla::PropSetSimple original;
    const std::array<std::string, 6> keys = {"", "fold", "lex.keyword", std::string("a\0b", 3), "한글", std::string(1024, 'k')};
    const std::array<std::string, 19> values = {"", "0", "1", "-1", "+42tail", "  \t-73.5", "\v\f\r\n12suffix", "invalid",
        "2147483647", "2147483648", "-2147483649", "9999999999999999999999999999999999999999",
        std::string("\0after", 6), std::string("123\0trailing", 12), "--5", "+ 4", "한글", std::string(1000, 'x'), "-0"};
    for (const auto &key : keys) {
        if (std::strcmp(port.Get(key), original.Get(key)) || port.GetInt(key, -17) != original.GetInt(key, -17)) return false;
        for (const auto &value : values) {
            if (port.Set(key, value) != original.Set(key, value)) return false;
            if (port.Set(key, value) != original.Set(key, value)) return false;
            if (std::strcmp(port.Get(key), original.Get(key))) return false;
            for (const int fallback : {-17, 0, 2147483647}) {
                if (port.GetInt(key, fallback) != original.GetInt(key, fallback)) {
                    std::fprintf(stderr, "GetInt mismatch value=%s: %d != %d\n", value.c_str(), port.GetInt(key, fallback), original.GetInt(key, fallback));
                    return false;
                }
            }
        }
    }
    port.Set("stable", "persistent"); original.Set("stable", "persistent");
    const char *portPointer = port.Get("stable");
    const char *originalPointer = original.Get("stable");
    for (int index = 0; index < 4096; ++index) {
        const auto key = std::to_string(index);
        const auto value = std::to_string(index * -13);
        if (port.Set(key, value) != original.Set(key, value)) return false;
        if (port.GetInt(key) != original.GetInt(key)) return false;
    }
    // A lexer hands out the value pointer; it stays valid while other keys change.
    if (port.Get("stable") != portPointer || original.Get("stable") != originalPointer ||
        std::strcmp(portPointer, originalPointer)) {
        std::fprintf(stderr, "Property value pointer moved\n");
        return false;
    }
    if (port.Set("stable", std::string_view(port.Get("stable") + 1, 5)) !=
        original.Set("stable", std::string_view(original.Get("stable") + 1, 5))) return false;
    if (std::strcmp(port.Get("stable"), original.Get("stable"))) return false;
    port.Set(port.Get("stable"), "aliased key");
    original.Set(original.Get("stable"), "aliased key");
    return std::strcmp(port.Get("ersis"), original.Get("ersis")) == 0;
}

bool CompareCategories() {
    for (int character = -4; character <= 0x110004; ++character) {
        if (notex_test_category(character) != static_cast<int>(Lexilla::CategoriseCharacter(character)) ||
            notex_test_xid_start(character) != Lexilla::IsXidStart(character) ||
            notex_test_xid_continue(character) != Lexilla::IsXidContinue(character)) {
            std::fprintf(stderr, "Character category mismatch U+%X\n", static_cast<unsigned>(character));
            return false;
        }
    }
    return true;
}
}

extern "C" bool notex_compare_lexlib_reference() noexcept {
    try {
        if (!CompareWords()) { std::fprintf(stderr, "Rust WordList mismatch\n"); return false; }
        if (!CompareProperties()) { std::fprintf(stderr, "Rust property set mismatch\n"); return false; }
        if (!CompareCategories()) { std::fprintf(stderr, "Rust character category mismatch\n"); return false; }
        std::puts("PASS: Rust WordList, property set and Unicode categories/identifiers match the original Lexilla");
        return true;
    } catch (...) { return false; }
}
