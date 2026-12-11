// The Rust lexer catalogue and its exported C entry points compared with the
// original Lexilla catalogue (lexilla/src/Lexilla.cxx over the original lexers).
#include <array>
#include <cstdio>
#include <cstring>
#include "ILexer.h"
#include "Lexilla.h"

extern "C" {
int __stdcall NotexReferenceGetLexerCount();
void __stdcall NotexReferenceGetLexerName(unsigned int, char *, int);
LexerFactoryFunction __stdcall NotexReferenceGetLexerFactory(unsigned int);
Scintilla::ILexer5 *__stdcall NotexReferenceCreateLexer(const char *);
const char *__stdcall NotexReferenceLexerNameFromID(int);
const char *__stdcall NotexReferenceGetLibraryPropertyNames();
const char *__stdcall NotexReferenceGetNameSpace();
}

namespace {
bool Text(const char *a, const char *b) { return (!a || !b) ? a == b : std::strcmp(a, b) == 0; }
bool Catalogue() {
    const int count = GetLexerCount();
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
            // A class lexer implemented in Rust has its own factory: it must
            // exist exactly where the original has one and build the same lexer.
            if (!portFactory != !originalFactory) return false;
            if (portFactory) {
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
    SetLibraryProperty("missing", "value");
    return GetLexerCount() == count;
}
}
extern "C" bool notex_compare_lexer_catalogue_reference() {
    try {
        if (!Catalogue()) { std::fprintf(stderr, "Lexer catalogue mismatch\n"); return false; }
        std::puts("PASS: Rust catalogue names, identifiers, factories and created lexers match the original catalogue");
        return true;
    } catch (...) { return false; }
}
