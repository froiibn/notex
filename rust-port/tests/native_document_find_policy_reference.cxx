#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla
#include "notex_document_find_policy_ffi.h"
namespace NotexDocumentFindPolicyReference{
using namespace Scintilla;using namespace NotexReferenceScintilla::Internal;
constexpr int CpUtf8=65001;using CharBytes=std::array<unsigned char,UTF8MaxBytes>;
constexpr unsigned char MakeLowerCase(unsigned char c)noexcept{return c>='A'&&c<='Z'?c+('a'-'A'):c;}
struct SplitView{const char*segment1;const char*segment2;size_t length1,length;char CharAt(Sci::Position p)const noexcept{return p<0||static_cast<size_t>(p)>=length?0:(static_cast<size_t>(p)<length1?segment1[p]:segment2[p]);}};
#include "notex_reference_document_find_policy_split_char.inc"
#include "notex_reference_document_find_policy_split_match.inc"
struct CellBuffer{std::string bytes;size_t gap=0;Sci::Position Length()const noexcept{return bytes.size();}unsigned char UCharAt(Sci::Position p)const noexcept{return p>=0&&p<Length()?bytes[p]:0;}char CharAt(Sci::Position p)const noexcept{return static_cast<char>(UCharAt(p));}SplitView AllView()const{return{bytes.data(),bytes.data(),gap,bytes.size()};}};
struct Model;struct CharClassify{Model*owner;};
struct CaseFolder{Model*owner;size_t Fold(char*,size_t,const char*,size_t);};
struct RegexSearchBase{Model*owner;Sci::Position FindText(Model*,Sci::Position,Sci::Position,const char*,bool,bool,bool,FindOption,Sci::Position*);};
RegexSearchBase*CreateRegexSearch(CharClassify*);
struct Model{
CellBuffer cb;int dbcsCodePage=0;CharClassify charClass{this};std::unique_ptr<CaseFolder>pcf;std::unique_ptr<RegexSearchBase>regex;int throwAt=-1;mutable std::vector<std::tuple<int,Sci::Position,Sci::Position,std::string>>events;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,std::string text={})const{events.emplace_back(op,a,b,std::move(text));if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected document find callback failure");}
Sci::Position LengthNoExcept()const noexcept{return cb.Length();}bool IsCrLf(Sci::Position p)const noexcept{return cb.CharAt(p)=='\r'&&cb.CharAt(p+1)=='\n';}bool IsDBCSLeadByteNoExcept(char c)const noexcept{return DBCSIsLeadByte(dbcsCodePage,c);}bool IsDBCSDualByteAt(Sci::Position p)const noexcept{return IsDBCSLeadByteNoExcept(cb.CharAt(p))&&DBCSIsTrailByte(dbcsCodePage,cb.CharAt(p+1));}
bool InGoodUTF8(Sci::Position,Sci::Position&,Sci::Position&)const noexcept;Sci::Position MovePositionOutsideChar(Sci::Position,Sci::Position,bool)const noexcept;Sci::Position NextPosition(Sci::Position,int)const noexcept;bool NextCharacter(Sci::Position&,int)const noexcept;
bool MatchesWordOptions(bool word,bool wordStart,Sci::Position p,Sci::Position length)const{if(word||wordStart)Hit(12,p,length);return(!word&&!wordStart)||(word&&(p+length)%3==0)||(wordStart&&p%2==0);}
};
#define Document Model
#include "notex_reference_document_find_policy_movement.inc"
#undef Document
size_t CaseFolder::Fold(char*out,size_t capacity,const char*input,size_t length){owner->Hit(9,length,capacity,std::string(input,length));size_t used=0;for(size_t i=0;i<length;++i){if(i+1<length&&static_cast<unsigned char>(input[i])==0xc3&&static_cast<unsigned char>(input[i+1])==0x9f){if(used+2>capacity)return 0;out[used++]='s';out[used++]='s';++i;}else{if(used>=capacity)return 0;out[used++]=MakeLowerCase(input[i]);}}return used;}
RegexSearchBase*CreateRegexSearch(CharClassify*c){c->owner->Hit(2);return new RegexSearchBase{c->owner};}
Sci::Position RegexSearchBase::FindText(Model*,Sci::Position min,Sci::Position max,const char*pattern,bool matchCase,bool word,bool wordStart,FindOption flags,Sci::Position*length){owner->Hit(3,min,max,std::to_string(static_cast<int>(flags))+":"+std::to_string(matchCase)+":"+std::to_string(word)+":"+std::to_string(wordStart)+":"+(pattern?std::string(pattern,*length):"<null>"));*length=matchCase?2:3;return min<=max?min+1:max;}
struct OriginalDocument:Model{Sci::Position FindText(Sci::Position,Sci::Position,const char*,FindOption,Sci::Position*);};
struct OwnedDocument:Model{Sci::Position FindText(Sci::Position,Sci::Position,const char*,FindOption,Sci::Position*);};
#define Document OriginalDocument
#include "notex_reference_document_find_policy.inc"
#undef Document
#define Document OwnedDocument
Sci::Position Document::FindText(Sci::Position minPos,Sci::Position maxPos,const char*search,FindOption flags,Sci::Position*length){
#include "notex_document_find_policy_body.inc"
}
#undef Document
bool Compare(){size_t cases=0;uint32_t random=0x83192381;const auto next=[&](){random=random*1664525+1013904223;return random>>8;};for(int sample=0;sample<96;++sample){std::string bytes=sample==0?"":"Ab ab STRASSE Stra\xc3\x9f" "e \xe3\x81\x82 \x81\x40\xb0\xa1\r\n";for(int i=0;i<sample%17;++i)bytes+=static_cast<char>(next());for(int page:{0,65001,932,936,949,950,1361})for(int gap=0;gap<3;++gap)for(int query=0;query<24;++query)for(int fail:{-1,1,2,3,4,5}){
OriginalDocument a;OwnedDocument b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->cb.bytes=bytes;m->cb.gap=gap==0?0:gap==1?bytes.size():bytes.size()/2;m->dbcsCodePage=page;m->throwAt=fail;m->pcf=std::make_unique<CaseFolder>(CaseFolder{m});if(sample%3==0)m->regex=std::make_unique<RegexSearchBase>(RegexSearchBase{m});}
Sci::Position min=query%4==0?0:query%4==1?bytes.size():static_cast<Sci::Position>(next()%(bytes.size()+3))-1;Sci::Position max=query%4==0?bytes.size():query%4==1?0:static_cast<Sci::Position>(next()%(bytes.size()+3))-1;
const std::string specials[]={"a","AB","strasse","Stra\xc3\x9f" "e",std::string(1,'\0'),"\x80","\xe3\x81\x82","\xb0\xa1"};std::string pattern=query<8?specials[query]:bytes.substr(next()%(bytes.size()+1),1+next()%5);if(pattern.empty())pattern="x";int bits=(query+sample)%8;int raw=(bits&1?4:0)|(bits&2?2:0)|(bits&4?0x100000:0);if(query%9==0)raw|=0x200000|((sample%4)<<22);const auto flags=static_cast<FindOption>(raw);Sci::Position la=query==20?0:query==21?-1:pattern.size(),lb=la;const char*search=query==20||(query%9==0&&sample%5==0)?nullptr:pattern.data();bool fa=false,fb=false;Sci::Position pa=-99,pb=-99;try{pa=a.FindText(min,max,search,flags,&la);}catch(...){fa=true;}try{pb=b.FindText(min,max,search,flags,&lb);}catch(...){fb=true;}
if(fa!=fb||pa!=pb||la!=lb||a.events!=b.events||static_cast<bool>(a.regex)!=static_cast<bool>(b.regex)){std::fprintf(stderr,"document find policy mismatch sample=%d page=%d gap=%d query=%d fail=%d range=%lld..%lld flags=%x pos=%lld/%lld length=%lld/%lld throws=%d/%d events=%zu/%zu\n",sample,page,gap,query,fail,static_cast<long long>(min),static_cast<long long>(max),raw,static_cast<long long>(pa),static_cast<long long>(pb),static_cast<long long>(la),static_cast<long long>(lb),fa,fb,a.events.size(),b.events.size());for(const auto&[op,x,y,text]:a.events)std::fprintf(stderr," A %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());for(const auto&[op,x,y,text]:b.events)std::fprintf(stderr," B %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());return false;}++cases;
}}std::printf("PASS document full find controller: %zu UTF8/DBCS/ANSI/flags/range/gap/NUL/regex-lazy/word/fold/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_document_find_policy_reference(){return NotexDocumentFindPolicyReference::Compare();}
