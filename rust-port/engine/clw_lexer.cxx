// Clarion native ABI; scanner and folding are implemented in Rust.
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
extern "C" void notex_clw_lex(void *,const void *,size_t,size_t,int,bool);
extern "C" void notex_clw_fold(void *,size_t,size_t,int);
namespace {
bool Valid(Sci_PositionU start,Sci_Position length,Accessor &s) {const auto size=static_cast<Sci_PositionU>(s.Length());return length>=0&&start<=size&&static_cast<Sci_PositionU>(length)<=size-start;}
void Sensitive(Sci_PositionU start,Sci_Position length,int init,WordList **words,Accessor &s){if(Valid(start,length,s))notex_clw_lex(&s,words,start,static_cast<size_t>(length),init,true);}
void Insensitive(Sci_PositionU start,Sci_Position length,int init,WordList **words,Accessor &s){if(Valid(start,length,s))notex_clw_lex(&s,words,start,static_cast<size_t>(length),init,false);}
void Fold(Sci_PositionU start,Sci_Position length,int init,WordList **,Accessor &s){if(Valid(start,length,s))notex_clw_fold(&s,start,static_cast<size_t>(length),init);}
const char *const descriptions[]={"Clarion Keywords","Compiler Directives","Built-in Procedures and Functions","Runtime Expressions","Structure and Data Types","Attributes","Standard Equates","Reserved Words (Labels)","Reserved Words (Procedure Labels)",nullptr};
}
extern const LexerModule lmClw(SCLEX_CLW,Sensitive,"clarion",Fold,descriptions);
extern const LexerModule lmClwNoCase(SCLEX_CLWNOCASE,Insensitive,"clarionnocase",Fold,descriptions);
