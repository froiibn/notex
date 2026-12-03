// Native Matlab and Octave adapters around Rust lexing/folding.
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
extern "C" void notex_matlab_lex(void *, const void *, size_t, size_t, int, bool);
extern "C" void notex_matlab_fold(void *, size_t, size_t, bool);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexMatlab(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_matlab_lex(&source, words, start, static_cast<size_t>(length), init, true);
}
void LexOctave(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_matlab_lex(&source, words, start, static_cast<size_t>(length), init, false);
}
void FoldMatlab(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &source) {
 if (Valid(start, length, source)) notex_matlab_fold(&source, start, static_cast<size_t>(length), true);
}
void FoldOctave(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &source) {
 if (Valid(start, length, source)) notex_matlab_fold(&source, start, static_cast<size_t>(length), false);
}
const char *const descriptions[] = {"Keywords", nullptr};
}
extern const LexerModule lmMatlab(SCLEX_MATLAB, LexMatlab, "matlab", FoldMatlab, descriptions);
extern const LexerModule lmOctave(SCLEX_OCTAVE, LexOctave, "octave", FoldOctave, descriptions);
