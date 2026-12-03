// Native ABI adapter for Rust Objective-C styling and folding.
// Based on LexObjC.cxx by Neil Hodgson and Don Ho. See ../../lexilla/License.txt.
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
void notex_objc_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_objc_fold(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
const char *notex_objc_word_at(WordList *const *words, size_t index) { return words[3]->WordAt(index); }
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexObjC(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_objc_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldObjC(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_objc_fold(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "Primary keywords and identifiers", "Secondary keywords and identifiers", "Documentation comment keywords", "Fold header keywords", nullptr };
}
extern const LexerModule lmObjC(SCLEX_OBJC, LexObjC, "objc", FoldObjC, descriptions);
