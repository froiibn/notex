// Native Nsis ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_nsis_lex(void *, const void *, size_t, size_t);
extern "C" void notex_nsis_fold(void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexNsis(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_nsis_lex(&source, words, start, static_cast<size_t>(length));
}
void FoldNsis(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_nsis_fold(&source, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"Functions", "Variables", "Lables", "UserDefined", nullptr};
}
extern const LexerModule lmNsis(SCLEX_NSIS, LexNsis, "nsis", FoldNsis, descriptions);
