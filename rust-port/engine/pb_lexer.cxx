// Native PowerBasic ABI adapter. Lexing and folding live in Rust.
// Based on LexPB.cxx by Roland Walter. See ../../lexilla/License.txt.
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
void notex_pb_lex(void *, const void *, size_t, size_t, int);
void notex_pb_fold(void *, size_t, size_t);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
    return length >= 0 && start <= static_cast<Sci_PositionU>(source.Length())
        && static_cast<Sci_PositionU>(length) <= static_cast<Sci_PositionU>(source.Length()) - start;
}
void LexPB(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
    if (Valid(start, length, source)) notex_pb_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldPB(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &source) {
    if (Valid(start, length, source)) notex_pb_fold(&source, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"Keywords", nullptr};
}
extern const LexerModule lmPB(SCLEX_POWERBASIC, LexPB, "powerbasic", FoldPB, descriptions);
