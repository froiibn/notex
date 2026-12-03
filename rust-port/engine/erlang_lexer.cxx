// Native ABI adapter for the Rust Erlang lexer. See ../../lexilla/License.txt.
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
void notex_erlang_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_erlang_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexErlang(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_erlang_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldErlang(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_erlang_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "Erlang Reserved words", "Erlang BIFs", "Erlang Preprocessor", "Erlang Module Attributes", "Erlang Documentation", "Erlang Documentation Macro", nullptr };
}
extern const LexerModule lmErlang(SCLEX_ERLANG, LexErlang, "erlang", FoldErlang, descriptions);
