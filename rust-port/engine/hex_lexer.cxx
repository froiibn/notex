// Hex formats native ABI; parsing/checksums/folding are implemented in Rust.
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
extern "C" void notex_hex_lex(void *,size_t,size_t,int,int);
extern "C" void notex_ihex_fold(void *,size_t,size_t);
namespace{
bool Valid(Sci_PositionU start,Sci_Position length,Accessor &s){const auto size=static_cast<Sci_PositionU>(s.Length());return length>=0&&start<=size&&static_cast<Sci_PositionU>(length)<=size-start;}
void Srec(Sci_PositionU start,Sci_Position length,int init,WordList **,Accessor &s){if(Valid(start,length,s))notex_hex_lex(&s,start,static_cast<size_t>(length),init,0);}
void IHex(Sci_PositionU start,Sci_Position length,int init,WordList **,Accessor &s){if(Valid(start,length,s))notex_hex_lex(&s,start,static_cast<size_t>(length),init,1);}
void TEHex(Sci_PositionU start,Sci_Position length,int init,WordList **,Accessor &s){if(Valid(start,length,s))notex_hex_lex(&s,start,static_cast<size_t>(length),init,2);}
void Fold(Sci_PositionU start,Sci_Position length,int,WordList **,Accessor &s){if(Valid(start,length,s))notex_ihex_fold(&s,start,static_cast<size_t>(length));}
}
extern const LexerModule lmSrec(SCLEX_SREC,Srec,"srec",nullptr,nullptr);
extern const LexerModule lmIHex(SCLEX_IHEX,IHex,"ihex",Fold,nullptr);
extern const LexerModule lmTEHex(SCLEX_TEHEX,TEHex,"tehex",nullptr,nullptr);
