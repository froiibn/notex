// Native Dataflex ABI adapter. Actual lexing and folding live in Rust.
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
extern "C" void notex_dataflex_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_dataflex_fold(void *, size_t, size_t, int);
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
 const auto size = static_cast<Sci_PositionU>(source.Length());
 return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexDataflex(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_dataflex_lex(&source, words, start, static_cast<size_t>(length), init);
}
void FoldDataflex(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
 if (Valid(start, length, source)) notex_dataflex_fold(&source, start, static_cast<size_t>(length), init);
}
const char *const descriptions[] = {"Keywords", "Scope open", "Scope close", "Operators", nullptr};
}
extern const LexerModule lmDataflex(SCLEX_DATAFLEX, LexDataflex, "dataflex", FoldDataflex, descriptions);
