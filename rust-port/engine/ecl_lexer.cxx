// Native ECL ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_ecl_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_ecl_fold(void *, size_t, size_t, int);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexEcl(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_ecl_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldEcl(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_ecl_fold(&source, start, static_cast<size_t>(length), init);
}
const char *const descriptions[] = {"Keywords", nullptr};
}
extern const LexerModule lmECL(SCLEX_ECL, LexEcl, "ecl", FoldEcl, descriptions);
