// Native ABI adapter for the Rust MySQL lexer. See ../../lexilla/License.txt.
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
void notex_mysql_lex(Accessor *, WordList *[], Sci_PositionU, Sci_PositionU, int);
void notex_mysql_fold(Accessor *, Sci_PositionU, Sci_PositionU, int);
}
namespace {
bool Valid(Sci_PositionU start, Sci_Position length, Accessor &styler) {
    const auto size = static_cast<Sci_PositionU>(styler.Length());
    return start <= size && length >= 0 && static_cast<Sci_PositionU>(length) <= size - start;
}
void LexMySQL(Sci_PositionU start, Sci_Position length, int initial, WordList *words[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_mysql_lex(&styler, words, start, static_cast<Sci_PositionU>(length), initial);
}
void FoldMySQL(Sci_PositionU start, Sci_Position length, int initial, WordList *[], Accessor &styler) {
    if (Valid(start, length, styler)) notex_mysql_fold(&styler, start, static_cast<Sci_PositionU>(length), initial);
}
const char *const descriptions[] = { "Major Keywords", "Keywords", "Database Objects", "Functions", "System Variables", "Procedure keywords", "User Keywords 1", "User Keywords 2", "User Keywords 3", nullptr };
}
extern const LexerModule lmMySQL(SCLEX_MYSQL, LexMySQL, "mysql", FoldMySQL, descriptions);
