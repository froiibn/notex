// Original and migrated implementations coexist under distinct namespaces.
#include <array>
#include <cassert>
#include <cstring>
#include <cstdio>
#include <string>
#include <string_view>
#include <initializer_list>
#include <vector>
#include <limits>
#include "PropSetSimple.h"
#include "CharacterSet.h"
#include "InList.h"
#include "CharacterCategory.h"
#undef PROPSETSIMPLE_H
#undef CHARACTERSET_H
#undef INLIST_H
#undef CHARACTERCATEGORY_H
#define Lexilla NotexReferenceLexilla
#include "PropSetSimple.h"
#include "../../lexilla/lexlib/CharacterSet.h"
#include "InList.h"
#include "CharacterCategory.h"
#undef Lexilla

namespace {
namespace Original = NotexReferenceLexilla;
bool CompareProperties() {
    Lexilla::PropSetSimple port;
    Original::PropSetSimple original;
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
                if (port.GetInt(key, fallback) != original.GetInt(key, fallback)) return false;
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
    if (port.Get("stable") != portPointer || original.Get("stable") != originalPointer ||
        std::strcmp(portPointer, originalPointer)) return false;
    // Views can refer to a property's own storage during an update.
    if (port.Set("stable", std::string_view(port.Get("stable") + 1, 5)) !=
        original.Set("stable", std::string_view(original.Get("stable") + 1, 5))) return false;
    if (std::strcmp(port.Get("stable"), original.Get("stable"))) return false;
    port.Set(port.Get("stable"), "aliased key");
    original.Set(original.Get("stable"), "aliased key");
    return std::strcmp(port.Get("ersis"), original.Get("ersis")) == 0;
}

bool CompareCharacters() {
    for (int a = 0; a < 256; ++a) {
        for (int b = 0; b < 256; ++b) {
            const char left[] = {'a', static_cast<char>(a), 'z', 0};
            const char right[] = {'A', static_cast<char>(b), 'Z', 0};
            if (Lexilla::CompareCaseInsensitive(left, right) != Original::CompareCaseInsensitive(left, right)) return false;
            if (Lexilla::CompareCaseInsensitive(left + 1, right + 1) != Original::CompareCaseInsensitive(left + 1, right + 1)) return false;
            for (size_t count = 0; count <= 5; ++count) {
                if (Lexilla::CompareNCaseInsensitive(left, right, count) != Original::CompareNCaseInsensitive(left, right, count)) return false;
            }
            for (size_t length = 0; length <= 4; ++length) {
                const auto first = std::string_view(left, length);
                const auto second = std::string_view(right, length);
                if (Lexilla::EqualCaseInsensitive(first, second) != Original::EqualCaseInsensitive(first, second)) return false;
                if (Lexilla::EqualCaseInsensitive(first, std::string_view(right, 4 - length)) !=
                    Original::EqualCaseInsensitive(first, std::string_view(right, 4 - length))) return false;
            }
        }
    }
    return Lexilla::EqualCaseInsensitive({}, {}) && Original::EqualCaseInsensitive({}, {});
}

bool CompareLists() {
    for (int ch = 0; ch < 256; ++ch) {
        const char raw[] = {static_cast<char>(ch), 0, 'x'};
        const std::array<std::string_view, 7> values = {std::string_view{}, std::string_view(raw, 3), "a", "Alpha", "ALPHA", "missing", std::string_view(raw, 1)};
        for (const std::string_view value : values) {
            const auto list = {std::string_view{}, std::string_view("Alpha"), std::string_view("a"), std::string_view(raw, 3)};
            if (Lexilla::InList(value, list) != Original::InList(value, list)) return false;
            if (Lexilla::InListCaseInsensitive(value, list) != Original::InListCaseInsensitive(value, list)) return false;
            if (Lexilla::InList(value, {}) || Original::InList(value, {})) return false;
        }
    }
    return true;
}

bool CompareUnicode() {
    for (int character = -4; character <= 0x110004; ++character) {
        if (static_cast<int>(Lexilla::CategoriseCharacter(character)) != static_cast<int>(Original::CategoriseCharacter(character)) ||
            Lexilla::IsIdStart(character) != Original::IsIdStart(character) ||
            Lexilla::IsIdContinue(character) != Original::IsIdContinue(character) ||
            Lexilla::IsXidStart(character) != Original::IsXidStart(character) ||
            Lexilla::IsXidContinue(character) != Original::IsXidContinue(character)) return false;
    }
    Lexilla::CharacterCategoryMap port;
    Original::CharacterCategoryMap original;
    if (port.Size() != 256 || port.Size() != original.Size()) return false;
    for (const int size : {std::numeric_limits<int>::min(), 0, 255, 257, 4096, 0x110000, std::numeric_limits<int>::max(), 512}) {
        port.Optimize(size); original.Optimize(size);
        if (port.Size() != original.Size()) return false;
        for (int character = -1; character <= port.Size() + 2; ++character) {
            if (static_cast<int>(port.CategoryFor(character)) != static_cast<int>(original.CategoryFor(character))) return false;
        }
        for (const int character : {std::numeric_limits<int>::min(), std::numeric_limits<int>::max()}) {
            if (static_cast<int>(port.CategoryFor(character)) != static_cast<int>(original.CategoryFor(character))) return false;
        }
    }
    return true;
}
}

extern "C" bool notex_compare_lexilla_support_reference() noexcept {
    try {
        if (!CompareProperties()) { std::fprintf(stderr, "Property map mismatch\n"); return false; }
        if (!CompareCharacters()) { std::fprintf(stderr, "Byte comparison mismatch\n"); return false; }
        if (!CompareLists()) { std::fprintf(stderr, "String list mismatch\n"); return false; }
        if (!CompareUnicode()) { std::fprintf(stderr, "Unicode category or identifier mismatch\n"); return false; }
        std::puts("PASS: original Lexilla property lifecycle, CRT values, 65536 byte pairs, string lists and full Unicode categories/identifiers");
        return true;
    } catch (...) { return false; }
}
