// TADS3 ABI only; tokenization, embedded strings/HTML and folding are Rust.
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
void notex_tads3_lex(void *, const void *, size_t, size_t, int);
void notex_tads3_fold(void *, size_t, size_t, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
    const auto size = static_cast<Sci_PositionU>(source.Length());
    return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void Lex(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
    if (Valid(start, length, source)) notex_tads3_lex(&source, words, start, static_cast<size_t>(length), init);
}
void Fold(Sci_PositionU start, Sci_Position length, int init, WordList *[], Accessor &source) {
    if (Valid(start, length, source)) notex_tads3_fold(&source, start, static_cast<size_t>(length), init);
}
const char *const words[] = {"TADS3 Keywords", "User defined 1", "User defined 2", "User defined 3", nullptr};
}
extern const LexerModule lmTADS3(SCLEX_TADS3, Lex, "tads3", Fold, words);
