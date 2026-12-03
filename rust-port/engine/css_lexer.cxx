// Native CSS ABI. Algorithms are implemented in Rust. See ../../lexilla/License.txt.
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
void notex_css_lex(void *, const void *, size_t, size_t, int);
void notex_css_fold(void *, size_t, size_t);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &source) {
    const auto size = static_cast<Sci_PositionU>(source.Length());
    return length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start;
}
void Lex(Sci_PositionU start, Sci_Position length, int init, WordList *words[], Accessor &source) {
    if (Valid(start, length, source)) notex_css_lex(&source, words, start, static_cast<size_t>(length), init);
}
void Fold(Sci_PositionU start, Sci_Position length, int, WordList *[], Accessor &source) {
    if (Valid(start, length, source)) notex_css_fold(&source, start, static_cast<size_t>(length));
}
const char *const words[] = {"CSS1 Properties", "Pseudo-classes", "CSS2 Properties", "CSS3 Properties",
    "Pseudo-elements", "Browser-Specific CSS Properties", "Browser-Specific Pseudo-classes",
    "Browser-Specific Pseudo-elements", nullptr};
}
extern const LexerModule lmCss(SCLEX_CSS, Lex, "css", Fold, words);
