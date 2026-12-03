// Native KVIrc ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_kvirc_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_kvirc_fold(void *, const void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexKvirc(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_kvirc_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldKvirc(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_kvirc_fold(&source, words, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"primary", "function_keywords", nullptr};
}
extern const LexerModule lmKVIrc(SCLEX_KVIRC, LexKvirc, "kvirc", FoldKvirc, descriptions);
