// Troff ABI adapter. All language parsing and folding is implemented in Rust.
#include <cassert>
#include <string>
#include <string_view>
#include "ILexer.h"
#include "SciLexer.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
using namespace Lexilla;
extern "C" {
void notex_troff_lex(void *, const void *, size_t, size_t);
void notex_troff_fold(void *, const void *, size_t, size_t);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
    const auto size = static_cast<Sci_PositionU>(source.Length());
    return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void Lex(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
    if (Valid(start, length, source)) notex_troff_lex(&source, words, start, static_cast<size_t>(length));
}
void Fold(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
    if (Valid(start, length, source)) notex_troff_fold(&source, words, start, static_cast<size_t>(length));
}
const char *const words[] = {"Predefined requests", "Flow control requests/commands with conditionals",
    "Flow control requests/commands without conditionals", "Requests and commands, initiating ignore blocks",
    "Requests and commands with end-macros", nullptr};
}
extern const LexerModule lmTroff(SCLEX_TROFF, Lex, "troff", Fold, words);
