// Native catalogue ABI for the Rust Nimrod lexer.
// Based on LexNimrod.cxx by Andreas Rumpf. See ../../lexilla/License.txt.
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
void notex_nimrod_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_nimrod_fold(Accessor *, Sci_PositionU, Sci_PositionU);
}
static void ColouriseNimrodDoc(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
    notex_nimrod_lex(&source, words, start, static_cast<Sci_PositionU>(length), init);
}
static void FoldNimrodDoc(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &source) {
    notex_nimrod_fold(&source, start, static_cast<Sci_PositionU>(length));
}
static const char *const descriptions[] = {"Keywords", nullptr};
extern const LexerModule lmNimrod(SCLEX_NIMROD, ColouriseNimrodDoc, "nimrod", FoldNimrodDoc, descriptions);
