// Native ABI adapter for the Rust OScript lexer.
// Based on LexOScript.cxx by Ferdinand Prantl. See ../../lexilla/License.txt.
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
void notex_oscript_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_oscript_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}

namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void ColouriseOScriptDoc(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) {
        styler.StartAt(start);
        styler.StartSegment(start);
        notex_oscript_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
    }
}
void FoldOScriptDoc(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler))
        notex_oscript_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = {
    "Keywords and reserved words", "Literal constants", "Literal operators",
    "Built-in value and reference types", "Built-in global functions", "Built-in static objects", nullptr
};
}
extern const LexerModule lmOScript(SCLEX_OSCRIPT, ColouriseOScriptDoc, "oscript", FoldOScriptDoc, descriptions);
