// Native MagikSF ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_magik_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_magik_fold(void *, const void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexMagik(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_magik_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldMagik(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_magik_fold(&source, words, start, static_cast<size_t>(length));
}
static const char * const magikWordListDesc[] = {
    "Accessors (local, global, self, super, thisthread)",
    "Pragmatic (pragma, private)",
    "Containers (method, block, proc)",
    "Flow (if, then, elif, else)",
    "Characters (space, tab, newline, return)",
    "Fold Containers (method, proc, block, if, loop)",
    0};


}
extern const LexerModule lmMagikSF(SCLEX_MAGIK, LexMagik, "magiksf", FoldMagik, magikWordListDesc);
