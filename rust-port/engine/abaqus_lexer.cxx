// Native Abaqus ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_abaqus_lex(void *, size_t, size_t, int);
extern "C" void notex_abaqus_fold(void *, size_t, size_t);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexAbaqus(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_abaqus_lex(&source, start, static_cast<size_t>(length), init);
}
void FoldAbaqus(Sci_PositionU start, Sci_Position length, int, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_abaqus_fold(&source, start, static_cast<size_t>(length));
}
const char *const descriptions[] = {"processors", "commands", "slashommands", "starcommands", "arguments", "functions", nullptr};
}
extern const LexerModule lmAbaqus(SCLEX_ABAQUS, LexAbaqus, "abaqus", FoldAbaqus, descriptions);
