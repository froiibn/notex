// Native Txt2tags ABI adapter; scanner implemented in Rust.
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
extern "C" void notex_txt2tags_lex(void *, size_t, size_t, int);
namespace {
void Lex(Sci_PositionU start, Sci_Position length, int init, WordList **, Accessor &source) {
 const auto size=static_cast<Sci_PositionU>(source.Length());
 if(length>=0 && start<=size && static_cast<Sci_PositionU>(length)<=size-start)
  notex_txt2tags_lex(&source,start,static_cast<size_t>(length),init);
}
}
extern const LexerModule lmTxt2tags(SCLEX_TXT2TAGS,Lex,"txt2tags");
