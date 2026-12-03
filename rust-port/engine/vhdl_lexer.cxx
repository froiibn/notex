// Native ABI adapter for the Rust VHDL lexer. See ../../lexilla/License.txt.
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
void notex_vhdl_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_vhdl_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexVHDL(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_vhdl_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldVHDL(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_vhdl_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "Keywords", "Operators", "Attributes", "Standard Functions", "Standard Packages", "Standard Types", "User Words", nullptr };
}
extern const LexerModule lmVHDL(SCLEX_VHDL, LexVHDL, "vhdl", FoldVHDL, descriptions);
