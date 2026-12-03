// Native ABI adapter for the Rust Modula lexer. See ../../lexilla/License.txt.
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
void notex_modula_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_modula_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexModula(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_modula_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldModula(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_modula_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "Keywords", "ReservedKeywords", "Operators", "PragmaKeyswords", "EscapeCodes", "DoxygeneKeywords", nullptr };
}
extern const LexerModule lmModula(SCLEX_MODULA, LexModula, "modula", FoldModula, descriptions);
