// User-language lexer ABI. Configuration parsing, nesting and folding are Rust.
#include <cassert>
#include <string>
#include <string_view>
#include "ILexer.h"
#include "SciLexer.h"
#include "PropSetSimple.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
using namespace Lexilla;
extern "C" {
void notex_user_lex(void *, const void *, size_t, size_t, int);
const char *notex_user_property(Accessor *source, const char *key) { return source->pprops->Get(key); }
int notex_user_word_count(WordList *const *words, size_t slot) { return words[slot]->Length(); }
const char *notex_user_word_at(WordList *const *words, size_t slot, int index) { return words[slot]->WordAt(index); }
}
namespace {
void Lex(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
    const auto size = static_cast<Sci_PositionU>(source.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_user_lex(&source, words, start, static_cast<size_t>(length), init);
}
void Fold(Sci_PositionU, Sci_Position, int, WordList *[], Accessor &) {}
const char *const words[] = {"Primary keywords and identifiers", "Secondary keywords and identifiers",
    "Documentation comment keywords", "Fold header keywords", nullptr};
}
extern const LexerModule lmUserDefine(SCLEX_USER, Lex, "user", Fold, words);
