// Native TCMD ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_tcmd_lex(void *, const void *, size_t, size_t);
extern "C" void notex_tcmd_fold(void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexTcmd(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_tcmd_lex(&source, words, start, static_cast<size_t>(length));
}
void FoldTcmd(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_tcmd_fold(&source, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"Internal Commands", "Aliases", nullptr};
}
extern const LexerModule lmTCMD(SCLEX_TCMD, LexTcmd, "tcmd", FoldTcmd, descriptions);
