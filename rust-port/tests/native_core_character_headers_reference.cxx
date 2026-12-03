#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>

// Only typed dependencies for Style's inline predicate; no paint/font behavior.
#define NOTEX_CORE_STYLE_TYPES \
namespace Internal {using XYPOSITION=float;using ColourRGBA=unsigned int;constexpr ColourRGBA black=0,white=0xffffff;class Font;} \
constexpr int FontSizeMultiplier=100; \
enum class FontWeight{Normal};enum class FontStretch{Normal};enum class CharacterSet{Default};enum class FontQuality{QualityDefault};
namespace NotexCoreHeadersOriginal { NOTEX_CORE_STYLE_TYPES }
namespace NotexCoreHeadersPort { NOTEX_CORE_STYLE_TYPES }
#undef NOTEX_CORE_STYLE_TYPES

#define private public
#define Scintilla NotexCoreHeadersOriginal
#include "../../scintilla/src/CharacterType.h"
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#include "../../scintilla/src/CharClassify.h"
#include "../../scintilla/src/CharacterCategoryMap.h"
#include "../../scintilla/src/UniqueString.h"
#include "../../scintilla/src/Style.h"
#undef Scintilla
#undef CHARACTERTYPE_H
#undef UNICONVERSION_H
#undef DBCS_H
#undef CHARCLASSIFY_H
#undef CHARACTERCATEGORYMAP_H
#undef UNIQUESTRING_H
#undef STYLE_H
#define Scintilla NotexCoreHeadersPort
#include "CharacterType.h"
#include "UniConversion.h"
#include "DBCS.h"
#include "CharClassify.h"
#include "CharacterCategoryMap.h"
#include "UniqueString.h"
#include "Style.h"
#undef Scintilla
#undef private

namespace NotexCoreHeadersOriginal::Internal {
#include "notex_reference_core_utf8_table.inc"
CharClassify::CharClassify(){}
CharacterCategoryMap::CharacterCategoryMap(){}
static unsigned categoryCalls=0;
CharacterCategory CategoriseCharacter(int v)noexcept{++categoryCalls;return static_cast<CharacterCategory>(static_cast<unsigned int>(v)%30);}
Style::Style(const char*name)noexcept:FontSpecification(name,defaultFontSize){}
}
namespace NotexCoreHeadersPort::Internal {
CharClassify::CharClassify(){}
CharacterCategoryMap::CharacterCategoryMap(){}
static unsigned categoryCalls=0;
CharacterCategory CategoriseCharacter(int v)noexcept{++categoryCalls;return static_cast<CharacterCategory>(static_cast<unsigned int>(v)%30);}
Style::Style(const char*name)noexcept:FontSpecification(name,defaultFontSize){}
}

namespace NotexCoreHeadersFixture {
namespace O=NotexCoreHeadersOriginal::Internal;
namespace P=NotexCoreHeadersPort::Internal;
enum class Signed:int{negative=-1,zero=0,max=INT_MAX};
enum class Unsigned:unsigned{zero=0,max=UINT_MAX};
struct Proxy {bool b;static inline int live=0;explicit Proxy(bool v):b(v){++live;}Proxy(const Proxy&o):b(o.b){++live;}~Proxy(){--live;}operator bool()const{ return b; }};
struct Value {int v;static inline unsigned calls=0;};
Proxy operator==(Value a,Value b){++Value::calls;return Proxy(a.v==b.v);}
Proxy operator||(const Proxy&a,const Proxy&b){Value::calls+=Proxy::live*100;return Proxy(a.b||b.b);}

template<class T>bool Case(T v){return O::MakeUpperCase(v)==P::MakeUpperCase(v)&&O::MakeLowerCase(v)==P::MakeLowerCase(v);}
extern "C" bool notex_compare_core_character_headers_reference(){
    static_assert(P::IsASpace(' ')&&P::IsControl(0)&&P::IsPunctuation('!'));
    static_assert(P::UTF8IsTrailByte(0x80)&&P::IsSurrogate(0xd800)&&P::DBCSIndex('\x81','\x40')==0x140);
    static_assert(P::AnyOf(-1,UINT_MAX)&&P::MakeUpperCase('a')=='A');
    static_assert(P::IsNullOrEmpty(nullptr)&&!P::IsNullOrEmpty("x"));
    size_t cases=0;
    for(int ch=-1024;ch<=65536;++ch){
#define MATCH(F) if(O::F(ch)!=P::F(ch))return false;
        MATCH(IsASpace) MATCH(IsSpaceOrTab) MATCH(IsControl) MATCH(IsEOLCharacter) MATCH(IsBreakSpace)
        MATCH(IsADigit) MATCH(IsASCII) MATCH(IsLowerCase) MATCH(IsUpperCase) MATCH(IsUpperOrLowerCase) MATCH(IsAlphaNumeric) MATCH(IsPunctuation)
#undef MATCH
        for(int base=-32;base<=128;++base)if(O::IsADigit(ch,base)!=P::IsADigit(ch,base))return false;
        if(!Case(ch)||!Case(static_cast<unsigned>(ch))||!Case(static_cast<char>(ch))||!Case(static_cast<unsigned char>(ch))||!Case(static_cast<short>(ch))||!Case(static_cast<unsigned short>(ch)))return false;
        const auto w=static_cast<wchar_t>(ch);
        if(O::IsSurrogate(w)!=P::IsSurrogate(w)||O::UTF16CharLength(w)!=P::UTF16CharLength(w)||O::UTF16LengthFromUTF8ByteCount(ch)!=P::UTF16LengthFromUTF8ByteCount(ch)||O::IsDBCSCodePage(ch)!=P::IsDBCSCodePage(ch))return false;
        if(O::AnyOf(ch,1,'a',UINT_MAX)!=P::AnyOf(ch,1,'a',UINT_MAX)||O::AnyOf(static_cast<unsigned>(ch),-1,2LL)!=P::AnyOf(static_cast<unsigned>(ch),-1,2LL)||O::AnyOf(ch)!=P::AnyOf(ch))return false;
        ++cases;
    }
    for(auto value:{LLONG_MIN,-9007199254740993LL,-1LL,0LL,1LL,LLONG_MAX})if(!Case(value)||!Case(static_cast<unsigned long long>(value)))return false;
    for(auto s:{Signed::negative,Signed::zero,Signed::max})for(auto u:{Unsigned::zero,Unsigned::max}){
        if(O::AnyOf(s,Signed::negative,Signed::zero)!=P::AnyOf(s,Signed::negative,Signed::zero)||O::AnyOf(u,Unsigned::zero)!=P::AnyOf(u,Unsigned::zero))return false;
        ++cases;
    }
    for(int a=0;a<256;++a)for(int b=0;b<256;++b){
        unsigned char text[4]={static_cast<unsigned char>(a),static_cast<unsigned char>(b),0x80,0x81};
        if(O::DBCSIndex(a,b)!=P::DBCSIndex(a,b)||O::UnicodeFromUTF8(text)!=P::UnicodeFromUTF8(text)||O::UTF8IsNEL(text)!=P::UTF8IsNEL(text)||O::UTF8IsSeparator(text)!=P::UTF8IsSeparator(text))return false;
        for(unsigned c:{0u,0x85u,0xa8u,0xa9u,255u})if(O::UTF8IsMultibyteLineEnd(a,b,c)!=P::UTF8IsMultibyteLineEnd(a,b,c))return false;
        if(O::UTF8IsTrailByte(a)!=P::UTF8IsTrailByte(a)||O::UTF8IsFirstByte(a)!=P::UTF8IsFirstByte(a)||O::UTF8IsAscii(static_cast<char>(a))!=P::UTF8IsAscii(static_cast<char>(a))||O::UTF8IsAscii(static_cast<unsigned char>(a))!=P::UTF8IsAscii(static_cast<unsigned char>(a)))return false;
        ++cases;
    }
    O::CharClassify oc;P::CharClassify pc;
    for(int k=0;k<256;++k){for(int c=0;c<256;++c){oc.charClass[c]=static_cast<O::CharacterClass>(k);pc.charClass[c]=static_cast<P::CharacterClass>(k);if(oc.IsWord(c)!=pc.IsWord(c))return false;}++cases;}
    O::CharacterCategoryMap om;P::CharacterCategoryMap pm;
    for(int size:{0,1,256,1024}){
        om.dense.resize(size);pm.dense.resize(size);for(int i=0;i<size;++i)om.dense[i]=pm.dense[i]=static_cast<unsigned char>(i);
        for(int ch=-1024;ch<2048;++ch){O::categoryCalls=P::categoryCalls=0;if(static_cast<int>(om.CategoryFor(ch))!=static_cast<int>(pm.CategoryFor(ch))||O::categoryCalls!=P::categoryCalls)return false;++cases;}
    }
    O::Style os;P::Style ps;
    for(bool c:{false,true})for(bool v:{false,true}){os.changeable=ps.changeable=c;os.visible=ps.visible=v;if(os.IsProtected()!=ps.IsProtected())return false;++cases;}
    for(const char* text:{static_cast<const char*>(nullptr),"","a","\x80"}){if(O::IsNullOrEmpty(text)!=P::IsNullOrEmpty(text))return false;++cases;}
    for(int v:{0,1,2}){Value::calls=0;const bool a=O::AnyOf(Value{v},Value{1},Value{2});const auto calls=Value::calls;Value::calls=0;const bool b=P::AnyOf(Value{v},Value{1},Value{2});if(a!=b||calls!=Value::calls||Proxy::live)return false;++cases;}
    uint64_t random=73;
    for(int i=0;i<100000;++i){
        random=random*6364136223846793005ULL+1442695040888963407ULL;
        const auto signedValue=static_cast<long long>(random);
        if(!Case(signedValue)||!Case(random))return false;
        if(O::AnyOf(signedValue,random,-1,0u,1ULL)!=P::AnyOf(signedValue,random,-1,0u,1ULL))return false;
        const auto count=static_cast<int>(random);
        if(notex_core_category_size(count)!=std::clamp(count,256,0x110000))return false;
        unsigned char bytes[4]={static_cast<unsigned char>(random),static_cast<unsigned char>(random>>8),static_cast<unsigned char>(random>>16),static_cast<unsigned char>(random>>24)};
        if(O::UnicodeFromUTF8(bytes)!=P::UnicodeFromUTF8(bytes)||O::UTF8IsSeparator(bytes)!=P::UTF8IsSeparator(bytes))return false;
        ++cases;
    }
    SYSTEM_INFO info{};GetSystemInfo(&info);
    auto memory=static_cast<unsigned char*>(VirtualAlloc(nullptr,info.dwPageSize*2,MEM_COMMIT|MEM_RESERVE,PAGE_READWRITE));
    if(!memory)return false;
    DWORD old=0;if(!VirtualProtect(memory+info.dwPageSize,info.dwPageSize,PAGE_NOACCESS,&old)){VirtualFree(memory,0,MEM_RELEASE);return false;}
    for(unsigned value=0;value<256;++value){
        auto end=memory+info.dwPageSize;
        end[-1]=static_cast<unsigned char>(value);
        if(value!=0xe2&&O::UTF8IsSeparator(end-1)!=P::UTF8IsSeparator(end-1))return false;
        if(value!=0xc2&&O::UTF8IsNEL(end-1)!=P::UTF8IsNEL(end-1))return false;
        if(O::UTF8BytesOfLead[value]==1&&O::UnicodeFromUTF8(end-1)!=P::UnicodeFromUTF8(end-1))return false;
        end[-2]=0xc2;
        if(O::UTF8IsNEL(end-2)!=P::UTF8IsNEL(end-2)||O::UnicodeFromUTF8(end-2)!=P::UnicodeFromUTF8(end-2))return false;
        end[-2]=static_cast<unsigned char>(value);end[-3]=0xe2;
        if(value!=0x80&&O::UTF8IsSeparator(end-3)!=P::UTF8IsSeparator(end-3))return false;
        ++cases;
    }
    VirtualFree(memory,0,MEM_RELEASE);
    static_assert(sizeof(O::CharClassify)==sizeof(P::CharClassify)&&sizeof(O::Style)==sizeof(P::Style)&&sizeof(O::CharacterCategoryMap)==sizeof(P::CharacterCategoryMap));
    std::printf("Core character header original differential passed: %zu cases\n",cases);return true;
}
}
