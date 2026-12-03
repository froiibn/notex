// Native ABI adapter for the Rust CoffeeScript lexer.
// Based on LexCoffeeScript.cxx by Neil Hodgson and Eric Promislow.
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
extern "C" {
void notex_coffeescript_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_coffeescript_fold(Accessor *, Sci_PositionU, Sci_PositionU);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void ColouriseCoffeeScriptDoc(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_coffeescript_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldCoffeeScriptDoc(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_coffeescript_fold(&styler, start, static_cast<Sci_PositionU>(length));
}
const char *const descriptions[] = { "Keywords", "Secondary keywords", "Unused", "Global classes", nullptr };
}
extern const LexerModule lmCoffeeScript(SCLEX_COFFEESCRIPT, ColouriseCoffeeScriptDoc, "coffeescript", FoldCoffeeScriptDoc, descriptions);
