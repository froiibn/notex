// Differential checks against the untouched shared lexer implementations.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdlib>
#include <cstring>
#include <cstdio>
#include <memory>
#include <map>
#include <string>
#include <string_view>
#include <vector>
#include "ILexer.h"
#include "Scintilla.h"
#include "SciLexer.h"
#include "PropSetSimple.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "LexerBase.h"
#include "LexerSimple.h"
#include "OptionSet.h"
#include "DefaultLexer.h"
#include "Lexilla.h"
#include "TestDocument.h"
#undef PROPSETSIMPLE_H
#undef WORDLIST_H
#undef LEXACCESSOR_H
#undef ACCESSOR_H
#undef LEXERMODULE_H
#undef LEXERBASE_H
#undef LEXERSIMPLE_H
#undef OPTIONSET_H
#undef DEFAULTLEXER_H
#define Lexilla NotexReferenceLexilla
#include "PropSetSimple.h"
#include "WordList.h"
#include "lexilla/lexlib/LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "LexerBase.h"
#include "LexerSimple.h"
#include "lexilla/lexlib/OptionSet.h"
#include "DefaultLexer.h"
#undef Lexilla

extern "C" {
Scintilla::ILexer5 *notex_lexer_catalogue_create(const Lexilla::LexerModule *) noexcept;
int __stdcall NotexReferenceGetLexerCount();
void __stdcall NotexReferenceGetLexerName(unsigned int, char *, int);
Lexilla::LexerFactoryFunction __stdcall NotexReferenceGetLexerFactory(unsigned int);
Scintilla::ILexer5 *__stdcall NotexReferenceCreateLexer(const char *);
const char *__stdcall NotexReferenceLexerNameFromID(int);
const char *__stdcall NotexReferenceGetLibraryPropertyNames();
const char *__stdcall NotexReferenceGetNameSpace();
}
void AddStaticLexerModule(const Lexilla::LexerModule *);
void NotexReferenceAddStaticLexerModule(const Lexilla::LexerModule *);

namespace {
namespace Original = NotexReferenceLexilla;
struct Range { size_t start; ptrdiff_t length; int style; };
Range portRange{}, originalRange{};
void PortFold(size_t start, ptrdiff_t length, int style, Lexilla::WordList *[], Lexilla::Accessor &) { portRange = {start, length, style}; }
void OriginalFold(size_t start, ptrdiff_t length, int style, Original::WordList *[], Original::Accessor &) { originalRange = {start, length, style}; }
void PortLex(size_t start, ptrdiff_t length, int, Lexilla::WordList *[], Lexilla::Accessor &accessor) {
    accessor.StartAt(start); accessor.StartSegment(start); accessor.ColourTo(start + length - 1, 7);
}
void OriginalLex(size_t start, ptrdiff_t length, int, Original::WordList *[], Original::Accessor &accessor) {
    accessor.StartAt(start); accessor.StartSegment(start); accessor.ColourTo(start + length - 1, 7);
}
bool Text(const char *a, const char *b) { return (!a || !b) ? a == b : std::strcmp(a, b) == 0; }
bool Defaults(Scintilla::ILexer5 *a, Scintilla::ILexer5 *b) {
    if (a->Version() != b->Version() || a->LineEndTypesSupported() != b->LineEndTypesSupported() ||
        a->NamedStyles() != b->NamedStyles() || !Text(a->GetName(), b->GetName()) || a->GetIdentifier() != b->GetIdentifier() ||
        !Text(a->PropertyNames(), b->PropertyNames()) || !Text(a->DescribeWordListSets(), b->DescribeWordListSets()) ||
        !Text(a->GetSubStyleBases(), b->GetSubStyleBases()) || a->DistanceToSecondaryStyles() != b->DistanceToSecondaryStyles()) return false;
    for (int style = 0; style < a->NamedStyles() + 3; ++style) {
        if (!Text(a->NameOfStyle(style), b->NameOfStyle(style)) || !Text(a->TagsOfStyle(style), b->TagsOfStyle(style)) ||
            !Text(a->DescriptionOfStyle(style), b->DescriptionOfStyle(style)) || a->StyleFromSubStyle(style) != b->StyleFromSubStyle(style) ||
            a->PrimaryStyleFromStyle(style) != b->PrimaryStyleFromStyle(style) || a->SubStylesStart(style) != b->SubStylesStart(style) ||
            a->SubStylesLength(style) != b->SubStylesLength(style) || a->AllocateSubStyles(style, 2) != b->AllocateSubStyles(style, 2)) return false;
    }
    for (const char *key : {"", "fold", "missing", "한글"}) {
        if (a->PropertyType(key) != b->PropertyType(key) || !Text(a->DescribeProperty(key), b->DescribeProperty(key)) ||
            !Text(a->PropertyGet(key), b->PropertyGet(key))) return false;
        for (const char *value : {"", "0", "1", "-1", "alpha beta", "한글"}) {
            if (a->PropertySet(key, value) != b->PropertySet(key, value) ||
                a->PropertySet(key, value) != b->PropertySet(key, value) || !Text(a->PropertyGet(key), b->PropertyGet(key))) return false;
        }
    }
    for (int index = 0; index < KEYWORDSET_MAX + 4; ++index) {
        for (const char *words : {"", "alpha beta", "beta alpha", "한글 키워드", "^GTK_"}) {
            if (a->WordListSet(index, words) != b->WordListSet(index, words) || a->WordListSet(index, words) != b->WordListSet(index, words)) return false;
        }
    }
    if (a->PrivateCall(0, nullptr) != b->PrivateCall(0, nullptr)) return false;
    a->FreeSubStyles(); b->FreeSubStyles(); a->SetIdentifiers(0, "one two"); b->SetIdentifiers(0, "one two");
    // The original has undefined behavior on negative indexes. The new bridge
    // must reject them safely without weakening valid-input compatibility.
    return a->WordListSet(-1, "invalid") == -1 && Text(a->NameOfStyle(-1), "") && Text(a->TagsOfStyle(-1), "");
}
template <typename Base> class DefaultFixture final : public Base {
public:
    using Base::Base;
    void SCI_METHOD Lex(size_t, ptrdiff_t, int, Scintilla::IDocument *) override {}
};
template <typename Interface> struct OptionFixture final : Interface {
    const char *PropertyNames() const noexcept override { return "fixture.flag\nfixture.number"; }
    int PropertyType(const char *name) const override { return std::strcmp(name, "fixture.number") == 0 ? SC_TYPE_INTEGER : SC_TYPE_BOOLEAN; }
    const char *DescribeProperty(const char *) const override { return "fixture description"; }
    const char *PropertyGet(const char *) const override { return "42"; }
    const char *DescribeWordListSets() const noexcept override { return "first\nsecond"; }
};
Scintilla::ILexer5 *ReentrantFactory() {
    return GetLexerCount() > 0 ? new DefaultFixture<Lexilla::DefaultLexer>("factory.fixture", 7004) : nullptr;
}
bool BaseAndModule() {
    const Lexilla::LexicalClass classes[] = {{7, "first", "code", "한글 설명"}, {42, "second", "comment", "second style"}};
    const Original::LexicalClass originalClasses[] = {{7, "first", "code", "한글 설명"}, {42, "second", "comment", "second style"}};
    const char *empty[] = {nullptr};
    const char *descriptions[] = {"", "keywords", "", "한글", nullptr};
    for (const auto words : std::array<const char *const *, 3>{nullptr, empty, descriptions}) {
        Lexilla::LexerModule a(7001, PortLex, "fixture", PortFold, words, classes, 2);
        Original::LexerModule b(7001, OriginalLex, "fixture", OriginalFold, words, originalClasses, 2);
        if (a.GetNumWordLists() != b.GetNumWordLists() || a.GetLanguage() != b.GetLanguage() || a.NamedStyles() != b.NamedStyles()) return false;
        for (int index = 0; index < a.GetNumWordLists(); ++index) if (!Text(a.GetWordListDescription(index), b.GetWordListDescription(index))) return false;
        if (!Text(a.GetWordListDescription(-1), "") || !Text(a.GetWordListDescription(100), "")) return false;
        auto port = a.Create(); auto original = b.Create();
        if (!Defaults(port, original)) { port->Release(); original->Release(); return false; }
        const std::string content = "zero\r\none\ntwo\rthree\n한글\n";
        TestDocument x, y; x.Set(content); y.Set(content);
        port->Lex(0, content.size(), 0, &x); original->Lex(0, content.size(), 0, &y);
        for (size_t position = 0; position < content.size(); ++position) if (x.StyleAt(position) != y.StyleAt(position) || x.StyleAt(position) != 7) return false;
        for (const char *fold : {"0", "1", "-1", "invalid"}) {
            port->PropertySet("fold", fold); original->PropertySet("fold", fold);
            for (size_t start = 0; start <= content.size(); ++start) {
                for (int style : {0, 19, 255}) {
                    portRange = originalRange = {9999, -9999, -7};
                    port->Fold(start, content.size() - start, style, &x);
                    original->Fold(start, content.size() - start, style, &y);
                    if (portRange.start != originalRange.start || portRange.length != originalRange.length || portRange.style != originalRange.style) return false;
                }
            }
        }
        port->Release(); original->Release();
    }
    DefaultFixture<Lexilla::DefaultLexer> port("default", 7002, classes, 2);
    DefaultFixture<Original::DefaultLexer> original("default", 7002, originalClasses, 2);
    if (!Defaults(&port, &original)) return false;
    OptionFixture<Lexilla::OptionSetInterface> portOptions;
    OptionFixture<Original::OptionSetInterface> originalOptions;
    port.SetOptionSet(&portOptions); original.SetOptionSet(&originalOptions);
    if (!Defaults(&port, &original) || port.PropertyType("fixture.number") != SC_TYPE_INTEGER) return false;
    return true;
}
bool Catalogue() {
    const int count = GetLexerCount();
    if (notex_lexer_catalogue_create(nullptr)) return false;
    AddStaticLexerModule(nullptr);
    if (GetLexerCount() != count) return false;
    if (count != 142 || count != NotexReferenceGetLexerCount() || !Text(GetNameSpace(), NotexReferenceGetNameSpace()) ||
        !Text(GetLibraryPropertyNames(), NotexReferenceGetLibraryPropertyNames())) return false;
    for (int index = 0; index <= count + 1; ++index) {
        for (int size = 1; size <= 64; ++size) {
            std::array<char, 80> a{}, b{}; a.fill('!'); b.fill('!');
            GetLexerName(index, a.data(), size); NotexReferenceGetLexerName(index, b.data(), size);
            if (a != b) return false;
        }
        if (index < count) {
            char name[128]{}; GetLexerName(index, name, sizeof(name));
            const auto portFactory = GetLexerFactory(index);
            const auto originalFactory = NotexReferenceGetLexerFactory(index);
            if (portFactory != originalFactory) {
                // A class lexer implemented in Rust has its own factory: it must
                // exist exactly where the original has one and build the same lexer.
                if (!portFactory || !originalFactory) return false;
                auto a = portFactory(); auto b = originalFactory();
                if (!a || !b || !Text(a->GetName(), b->GetName()) || a->GetIdentifier() != b->GetIdentifier() ||
                    a->Version() != b->Version() || !Text(a->PropertyNames(), b->PropertyNames()) ||
                    !Text(a->DescribeWordListSets(), b->DescribeWordListSets())) return false;
                a->Release(); b->Release();
            }
            auto a = CreateLexer(name); auto b = NotexReferenceCreateLexer(name);
            if (!a || !b || !Text(a->GetName(), b->GetName()) || a->GetIdentifier() != b->GetIdentifier()) return false;
            a->Release(); b->Release();
        }
    }
    for (int id = -10; id <= 1100; ++id) if (!Text(LexerNameFromID(id), NotexReferenceLexerNameFromID(id))) return false;
    if (CreateLexer("missing") || NotexReferenceCreateLexer("missing") || CreateLexer(nullptr) || GetLexerFactory(99999)) return false;
    char untouched = '!'; GetLexerName(0, &untouched, 0); if (untouched != '!') return false;
    // First matching duplicate wins, just like the original vector catalogue.
    static const Lexilla::LexerModule duplicate(100, PortLex, "a68k");
    AddStaticLexerModule(&duplicate); NotexReferenceAddStaticLexerModule(&duplicate);
    static const Lexilla::LexerModule appended(7003, PortLex, "notex.fixture");
    AddStaticLexerModule(&appended); NotexReferenceAddStaticLexerModule(&appended);
    if (GetLexerCount() != NotexReferenceGetLexerCount() || !Text(LexerNameFromID(7003), "notex.fixture")) return false;
    auto a = CreateLexer("notex.fixture"); auto b = NotexReferenceCreateLexer("notex.fixture");
    if (!a || !b || a->GetIdentifier() != b->GetIdentifier()) return false;
    a->Release(); b->Release();
    static const Lexilla::LexerModule factory(7004, ReentrantFactory, "factory.fixture");
    AddStaticLexerModule(&factory); NotexReferenceAddStaticLexerModule(&factory);
    if (GetLexerFactory(count + 2) != ReentrantFactory || GetLexerFactory(count + 2) != NotexReferenceGetLexerFactory(count + 2)) return false;
    a = CreateLexer("factory.fixture"); b = NotexReferenceCreateLexer("factory.fixture");
    if (!a || !b || a->GetIdentifier() != 7004 || b->GetIdentifier() != 7004) return false;
    a->Release(); b->Release();
    return true;
}
}
extern "C" bool notex_compare_lexer_base_reference() {
    try {
        if (!BaseAndModule()) { std::fprintf(stderr, "Shared lexer base/module mismatch\n"); return false; }
        if (!Catalogue()) { std::fprintf(stderr, "Lexer catalogue mismatch\n"); return false; }
        return true;
    } catch (...) { return false; }
}
