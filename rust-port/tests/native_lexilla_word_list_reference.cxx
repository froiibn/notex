// Keyword ownership and every lookup mode compared with the untouched source.
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <vector>
#include "WordList.h"
#undef WORDLIST_H
#define Lexilla NotexReferenceLexilla
#include "WordList.h"
#undef Lexilla

namespace {
namespace Original = NotexReferenceLexilla;
bool Check(const Lexilla::WordList &port, const Original::WordList &original,
    const std::vector<std::string> &queries, bool stored, bool knownStarts) {
    if (static_cast<bool>(port) != static_cast<bool>(original) || port.Length() != original.Length()) return false;
    if (stored) {
        for (int index = 0; index <= port.Length(); ++index) {
            if (std::strcmp(port.WordAt(index), original.WordAt(index))) return false;
        }
    }
    if (knownStarts) {
        for (int index = 0; index < 256; ++index) if (port.StartAt(index) != original.StartAt(index)) return false;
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

bool Compare() {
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
            Lexilla::WordList port(lineEnds);
            Original::WordList original(lineEnds);
            bool stored = false, knownStarts = false;
            if (port.StartAt(0) != original.StartAt(0) || !Check(port, original, queries, stored, knownStarts)) return false;
            for (size_t index = 0; index < lists.size(); ++index) {
                const bool changed = port.Set(lists[index].c_str(), lower);
                if (changed != original.Set(lists[index].c_str(), lower)) return false;
                if (changed) { stored = true; knownStarts = true; }
                if (!Check(port, original, queries, stored, knownStarts)) return false;
                const char *before = stored ? port.WordAt(0) : nullptr;
                if (port.Set(lists[index].c_str(), lower) || original.Set(lists[index].c_str(), lower)) return false;
                if (stored && port.WordAt(0) != before) return false;
                Lexilla::WordList other(!lineEnds);
                Original::WordList originalOther(!lineEnds);
                other.Set(lists[(index + 1) % lists.size()].c_str(), lower);
                originalOther.Set(lists[(index + 1) % lists.size()].c_str(), lower);
                if ((port != other) != (original != originalOther) || (other != port) != (originalOther != original)) return false;
                if (port.Length() > 2) {
                    port.SetWordAt(0, "zzreplacement"); original.SetWordAt(0, "zzreplacement");
                    if (!Check(port, original, queries, stored, knownStarts)) return false;
                }
                if (index % 7 == 0) {
                    port.Clear(); original.Clear(); stored = false;
                    if (!Check(port, original, queries, stored, knownStarts)) return false;
                    port.Clear(); original.Clear();
                }
            }
        }
    }
    return true;
}
}

extern "C" bool notex_compare_lexilla_word_list_reference() noexcept {
    try {
        const bool result = Compare();
        if (result) std::puts("PASS: original WordList parsing, ownership, ABI pointers, prefixes, abbreviations and abridged patterns");
        return result;
    } catch (...) { return false; }
}
