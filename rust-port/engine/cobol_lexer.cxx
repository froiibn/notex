// Native COBOL ABI adapter. Actual lexing and folding live in Rust.
// See ../../lexilla/License.txt.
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
extern "C" void notex_cobol_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_cobol_fold(void *, const void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexCobol(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_cobol_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldCobol(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_cobol_fold(&source, words, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"A Keywords", "B Keywords", "Extended Keywords", nullptr};
}
extern const LexerModule lmCOBOL(SCLEX_COBOL, LexCobol, "COBOL", FoldCobol, descriptions);
