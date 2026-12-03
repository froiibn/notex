// Thin native ABI adapter for the Rust Fortran and Fortran 77 lexers.
// Based on LexFortran.cxx by Chuan-jian Shen. See ../../lexilla/License.txt.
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
void notex_fortran_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int, bool);
void notex_fortran_fold(Accessor *, Sci_PositionU, Sci_PositionU, int, bool);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexFree(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_fortran_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial, false);
}
void LexFixed(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_fortran_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial, true);
}
void FoldFree(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_fortran_fold(&styler, start, static_cast<Sci_PositionU>(length), initial, false);
}
void FoldFixed(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_fortran_fold(&styler, start, static_cast<Sci_PositionU>(length), initial, true);
}
const char *const descriptions[] = { "Primary keywords and identifiers", "Intrinsic functions", "Extended and user defined functions", nullptr };
}
extern const LexerModule lmFortran(SCLEX_FORTRAN, LexFree, "fortran", FoldFree, descriptions);
extern const LexerModule lmF77(SCLEX_F77, LexFixed, "f77", FoldFixed, descriptions);
