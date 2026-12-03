// Native ABI adapter for the Rust AU3 lexer. See ../../lexilla/License.txt.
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
void notex_au3_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_au3_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexAU3(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_au3_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldAU3(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_au3_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "#autoit keywords", "#autoit functions", "#autoit macros", "#autoit Sent keys", "#autoit Pre-processors", "#autoit Special", "#autoit Expand", "#autoit UDF", nullptr };
}
extern const LexerModule lmAU3(SCLEX_AU3, LexAU3, "au3", FoldAU3, descriptions);
