#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ILexer.h"
#include "CharacterSet.h"
#include "LexAccessor.h"
#include "LexerModule.h"
#undef CHARACTERSET_H
#undef LEXACCESSOR_H
#undef LEXERMODULE_H
#define Lexilla NotexInlineOriginalLexilla
#include "../../lexilla/lexlib/CharacterSet.h"
#include "../../lexilla/lexlib/LexAccessor.h"
#include "../../lexilla/lexlib/LexerModule.h"
#undef Lexilla
namespace NotexLexerInlineReference{
enum class Wide:unsigned long long{small=1,maximum=ULLONG_MAX};
static_assert(Lexilla::IsASpace('\n')&&Lexilla::IsAHeXDigit('F')&&Lexilla::isoperator('~'));
static_assert(Lexilla::AnyOf(-1,2U,~0U)&&!Lexilla::AnyOf(4));
static_assert(Lexilla::AnyOf(Wide::small,Wide::maximum,Wide::small));
static_assert(Lexilla::MakeLowerCase('A')=='a'&&Lexilla::MakeUpperCase('z')=='Z');
static_assert(Lexilla::StartsWith("abc",'a')&&!Lexilla::StartsWith({},'a'));
static_assert(Lexilla::FoldLevelStart(0x12345678)==0x1234&&Lexilla::Maximum(-1,2)==2);
using Predicate=bool(*)(int)noexcept;
bool Characters(){size_t cases=0;const Predicate actual[]={Lexilla::IsASpace,Lexilla::IsASpaceOrTab,Lexilla::IsADigit,Lexilla::IsAHeXDigit,Lexilla::IsAnOctalDigit,Lexilla::IsASCII,Lexilla::IsLowerCase,Lexilla::IsUpperCase,Lexilla::IsUpperOrLowerCase,Lexilla::IsAlphaNumeric,Lexilla::isspacechar,Lexilla::iswordchar,Lexilla::iswordstart,Lexilla::isoperator,Lexilla::IsAGraphic};namespace O=NotexInlineOriginalLexilla;const Predicate original[]={O::IsASpace,O::IsASpaceOrTab,O::IsADigit,O::IsAHeXDigit,O::IsAnOctalDigit,O::IsASCII,O::IsLowerCase,O::IsUpperCase,O::IsUpperOrLowerCase,O::IsAlphaNumeric,O::isspacechar,O::iswordchar,O::iswordstart,O::isoperator,O::IsAGraphic};for(int ch=-512;ch<4096;++ch){for(size_t i=0;i<std::size(actual);++i){if(actual[i](ch)!=original[i](ch))return false;++cases;}for(int base=-4;base<40;++base){if(Lexilla::IsADigit(ch,base)!=O::IsADigit(ch,base))return false;++cases;}if(Lexilla::MakeUpperCase(ch)!=O::MakeUpperCase(ch)||Lexilla::MakeLowerCase(static_cast<char>(ch))!=O::MakeLowerCase(static_cast<char>(ch))||Lexilla::AnyOf(ch,2U,-1,7LL,ULLONG_MAX)!=O::AnyOf(ch,2U,-1,7LL,ULLONG_MAX))return false;++cases;}
for(long long ch:{LLONG_MIN,-1LL,65LL,97LL,LLONG_MAX})if(Lexilla::MakeLowerCase(ch)!=O::MakeLowerCase(ch)||Lexilla::MakeUpperCase(ch)!=O::MakeUpperCase(ch))return false;
for(std::string_view text:{std::string_view{},std::string_view("abc"),std::string_view("\0x",2)})for(int ch=-128;ch<256;++ch){if(Lexilla::StartsWith(text,static_cast<char>(ch))!=O::StartsWith(text,static_cast<char>(ch)))return false;
++cases;
}for(int a:{INT_MIN,-1,0,1,0x400,INT_MAX})for(int b:{0,1,0x400,0x7fff}){if(Lexilla::FoldLevelStart(a)!=O::FoldLevelStart(a)||Lexilla::FoldLevelForCurrentNext(a,b)!=O::FoldLevelForCurrentNext(a,b)||Lexilla::Maximum(a,b)!=O::Maximum(a,b))return false;
++cases;
}
std::printf("PASS lexer inline characters: %zu runtime-original/constexpr/classification/case/mixed-promotion/fold cases\n",cases);return true;}
enum class EncodingType{eightBit,unicode,dbcs};
struct Model;struct Document{Model*owner;int StyleAt(ptrdiff_t);bool SetStyles(ptrdiff_t,const char*);void StartStyling(ptrdiff_t);void DecorationSetCurrentIndicator(int);void DecorationFillRange(ptrdiff_t,int,ptrdiff_t);bool IsDBCSLeadByte(char);};
struct Model{Document document{this},*pAccess=&document;ptrdiff_t startPos=0,endPos=64,validLen=0,startPosStyling=0;char buf[4001]{},styleBuf[4000]{};EncodingType encodingType=EncodingType::eightBit;int seed=0,fail=-1,indicator=0;std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>>events;std::vector<unsigned char>styled;
void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0){events.emplace_back(op,a,b);if(static_cast<int>(events.size())==fail)throw std::runtime_error("inline accessor failure");}
void Fill(ptrdiff_t p){startPos=std::clamp<ptrdiff_t>(p-4,0,100);endPos=std::min<ptrdiff_t>(startPos+64,128);Hit(1,p);for(ptrdiff_t i=0;i<endPos-startPos;++i)buf[i]=static_cast<char>(i+startPos+seed);}
};
int Document::StyleAt(ptrdiff_t p){owner->Hit(2,p);return static_cast<char>(p*13+owner->seed);}
bool Document::SetStyles(ptrdiff_t n,const char*p){owner->Hit(3,n);owner->styled.assign(p,p+n);if(owner->seed%3==0){owner->validLen=7;owner->startPosStyling+=11;}return true;}
void Document::StartStyling(ptrdiff_t p){owner->Hit(6,p);if(owner->seed%5==0)owner->startPosStyling=-77;}
void Document::DecorationSetCurrentIndicator(int n){owner->Hit(8,n);owner->indicator=n;}
void Document::DecorationFillRange(ptrdiff_t start,int value,ptrdiff_t length){owner->Hit(9,start,length);owner->styled.push_back(static_cast<unsigned char>(value));}
bool Document::IsDBCSLeadByte(char ch){owner->Hit(10,static_cast<unsigned char>(ch));return static_cast<unsigned char>(ch)>=0x81;}
#define NOTEX_INLINE_METHODS char operator[](ptrdiff_t);char SafeGetCharAt(ptrdiff_t,char);bool IsLeadByte(char)const;int BufferStyleAt(ptrdiff_t)const;void Flush();void StartAt(size_t);void IndicatorFill(ptrdiff_t,ptrdiff_t,int,int);
struct Original:Model{NOTEX_INLINE_METHODS};struct Owned:Model{NOTEX_INLINE_METHODS};
#undef NOTEX_INLINE_METHODS
char Original::operator[](ptrdiff_t position){
#include "notex_reference_lexer_inline_accessor_index.inc"
}
char Original::SafeGetCharAt(ptrdiff_t position,char chDefault){
#include "notex_reference_lexer_inline_accessor_safe.inc"
}
bool Original::IsLeadByte(char ch)const{
#include "notex_reference_lexer_inline_accessor_lead.inc"
}
int Original::BufferStyleAt(ptrdiff_t position)const{
#include "notex_reference_lexer_inline_accessor_style.inc"
}
void Original::Flush(){
#include "notex_reference_lexer_inline_accessor_flush.inc"
}
void Original::StartAt(size_t start){
#include "notex_reference_lexer_inline_accessor_start.inc"
}
void Original::IndicatorFill(ptrdiff_t start,ptrdiff_t end,int indicator,int value){
#include "notex_reference_lexer_inline_accessor_indicator.inc"
}
#define LexAccessor Owned
#define OWNED_BODY(kind,args,returned,value) const int notexIndicatorValue=value;
// The production callback is instantiated in each owning method, so private
// fields and the const/read/write ABI are exercised without a surrogate policy.
char Owned::operator[](ptrdiff_t position){const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
const auto r=notex_lexer_inline(&context,0,position,0,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);return static_cast<char>(r);}
char Owned::SafeGetCharAt(ptrdiff_t position,char chDefault){const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
const auto r=notex_lexer_inline(&context,1,position,chDefault,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);return static_cast<char>(r);}
bool Owned::IsLeadByte(char ch)const{const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
const auto r=notex_lexer_inline(&context,2,ch,0,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);return r!=0;}
int Owned::BufferStyleAt(ptrdiff_t position)const{const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
const auto r=notex_lexer_inline(&context,3,position,0,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);return static_cast<int>(r);}
void Owned::Flush(){const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
notex_lexer_inline(&context,4,0,0,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);}
void Owned::StartAt(size_t start){const int notexIndicatorValue=0;
#include "notex_lexer_inline_accessor_callback.inc"
notex_lexer_inline(&context,5,static_cast<ptrdiff_t>(start),0,0,0,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);}
void Owned::IndicatorFill(ptrdiff_t start,ptrdiff_t end,int indicator,int value){const int notexIndicatorValue=value;
#include "notex_lexer_inline_accessor_callback.inc"
notex_lexer_inline(&context,6,start,end,indicator,value,callback,&frame);if(context.failure)std::rethrow_exception(context.failure);}
#undef OWNED_BODY
#undef LexAccessor
bool Accessors(){size_t cases=0;for(int seed=0;seed<400;++seed)for(int kind=0;kind<7;++kind)for(int fail=-1;fail<8;++fail){Original a;Owned b;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->fail=fail;e->startPos=seed%25;e->endPos=e->startPos+64;e->validLen=seed%17;e->startPosStyling=seed%21;e->encodingType=static_cast<EncodingType>(seed%3);for(int i=0;i<4000;++i)e->buf[i]=e->styleBuf[i]=static_cast<char>(seed+i*17);}bool fa=false,fb=false;ptrdiff_t ra=-1,rb=-1;auto run=[&](auto&e){switch(kind){case 0:return ptrdiff_t(e[seed%125]);case 1:return ptrdiff_t(e.SafeGetCharAt(seed%170-20,static_cast<char>(seed)));case 2:return ptrdiff_t(e.IsLeadByte(static_cast<char>(seed)));case 3:return ptrdiff_t(e.BufferStyleAt(seed%140-10));case 4:e.Flush();break;case 5:e.StartAt(seed%150);break;case 6:e.IndicatorFill(seed-77,seed*3,seed%5,seed);break;}return ptrdiff_t(0);};try{ra=run(a);}catch(...){fa=true;}try{rb=run(b);}catch(...){fb=true;}if(fa!=fb||ra!=rb||a.events!=b.events||a.startPos!=b.startPos||a.endPos!=b.endPos||a.validLen!=b.validLen||a.startPosStyling!=b.startPosStyling||a.indicator!=b.indicator||a.styled!=b.styled||std::memcmp(a.buf,b.buf,sizeof a.buf)){std::fprintf(stderr,"lexer inline accessor mismatch seed=%d kind=%d fail=%d\n",seed,kind,fail);return false;}++cases;}
std::printf("PASS lexer inline accessors: %zu cache/lead/style/flush-reentry/decoration/partial-throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_lexer_inline_reference(){return NotexLexerInlineReference::Characters()&&NotexLexerInlineReference::Accessors();}
