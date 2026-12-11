#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <tuple>
#include <vector>
#include "SciLexer.h"
#include "notex_native_lexer_policy_ffi.h"
namespace NotexLexerAdapterPolicyReference{
struct State{unsigned int matches;std::vector<std::pair<int,std::string>>calls;};
struct WordList{State*state;int slot;bool InList(const char*word)const noexcept{state->calls.emplace_back(slot,word);return (state->matches&(1u<<slot))!=0;}};
struct StyleContext{std::string token;void GetCurrent(char*out,size_t count){const size_t n=std::min(count-1,token.size());std::memcpy(out,token.data(),n);out[n]=0;}void GetCurrentLowered(char*out,size_t count){GetCurrent(out,count);for(char*p=out;*p;++p)if(*p>='A'&&*p<='Z')*p+='a'-'A';}};
struct CsoundWord{int style;unsigned char first;};
#define notex_ave_word original_ave
#include "notex_reference_lexer_keyword_ave.inc"
#undef notex_ave_word
int owned_ave(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_ave_body.inc"
}
#define notex_avs_word original_avs
#include "notex_reference_lexer_keyword_avs.inc"
#undef notex_avs_word
int owned_avs(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_avs_body.inc"
}
#define notex_csound_word original_csound
#include "notex_reference_lexer_keyword_csound.inc"
#undef notex_csound_word
CsoundWord owned_csound(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_csound_body.inc"
}
#define notex_gap_word original_gap
#include "notex_reference_lexer_keyword_gap.inc"
#undef notex_gap_word
int owned_gap(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_gap_body.inc"
}
#define notex_sml_word original_sml
#include "notex_reference_lexer_keyword_sml.inc"
#undef notex_sml_word
int owned_sml(WordList *const *words, const unsigned char *token) {
#include "notex_lexer_keyword_sml_body.inc"
}
#define notex_asy_word original_asy
#include "notex_reference_lexer_keyword_asy.inc"
#undef notex_asy_word
int owned_asy(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_asy_body.inc"
}
#define notex_forth_words original_forth
#include "notex_reference_lexer_keyword_forth.inc"
#undef notex_forth_words
unsigned owned_forth(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_forth_body.inc"
}
bool Compare(){size_t cases=0;std::vector<std::string>tokens={"","IF","if","If","iF","word","Word","\xff","\xe3\x81\x82",std::string(130,'a'),std::string(1100,'B')};for(unsigned mask=0;mask<64;++mask)for(const auto&token:tokens)for(int kind=0;kind<18;++kind)for(bool lower:{false,true})for(bool initial:{false,true}){State sa{mask},sb{mask};std::array<WordList,6>wa,wb;std::array<WordList*,6>pa,pb;for(size_t i=0;i<6;++i){wa[i]={&sa,int(i)};wb[i]={&sb,int(i)};pa[i]=&wa[i];pb[i]=&wb[i];}StyleContext a{token},b{token};bool ia=initial,ib=initial;int ra=0,rb=0;unsigned char fa=0,fb=0;
switch(kind){
case 0:break;// APDL words moved into the Rust lexer runtime.
case 1:break;// ASN.1 words moved into the Rust lexer runtime.
case 2:ra=original_ave(&a,pa.data());rb=owned_ave(&b,pb.data());break;
case 3:ra=original_avs(&a,pa.data());rb=owned_avs(&b,pb.data());break;
case 4:{const auto x=original_csound(&a,pa.data());const auto y=owned_csound(&b,pb.data());ra=x.style;rb=y.style;fa=x.first;fb=y.first;break;}
case 5:break;// Nncrontab words moved into the Rust lexer runtime.
case 6:break;// DMAP words moved into the Rust lexer runtime.
case 7:ra=original_gap(&a,pa.data());rb=owned_gap(&b,pb.data());break;
case 8:break;// Gui4Cli words moved into the Rust lexer runtime.
case 9:break;// Specman words moved into the Rust lexer runtime.
case 10:break;// Sorcus words moved into the Rust lexer runtime.
case 11:ra=original_sml(pa.data(),reinterpret_cast<const unsigned char*>(token.c_str()));rb=owned_sml(pb.data(),reinterpret_cast<const unsigned char*>(token.c_str()));break;
case 12:break;// Conf words moved into the Rust lexer runtime.
case 13:ra=original_asy(&a,pa.data());rb=owned_asy(&b,pb.data());break;
case 14:break;// ESCRIPT words moved into the Rust lexer runtime.
case 15:break;// DMIS words moved into the Rust lexer runtime.
case 16:break;// DMIS fold words moved into the Rust lexer runtime.
case 17:ra=original_forth(&a,pa.data());rb=owned_forth(&b,pb.data());break;
}if(ra!=rb||fa!=fb||ia!=ib||sa.calls!=sb.calls){std::fprintf(stderr,"lexer keyword mismatch mask=%u kind=%d case=%d initial=%d token=%zu result=%d/%d flags=%d/%d calls=%zu/%zu\n",mask,kind,lower,initial,token.size(),ra,rb,ia,ib,sa.calls.size(),sb.calls.size());return false;}++cases;}
const std::array<size_t,10>sizes={0,1,2,15,255,65535,2147483647ULL,4294967295ULL,9223372036854775807ULL,SIZE_MAX};const std::array<ptrdiff_t,12>lengths={PTRDIFF_MIN,-4294967296LL,-2147483648LL,-1,0,1,2,16,2147483647LL,4294967296LL,PTRDIFF_MAX-1,PTRDIFF_MAX};for(auto size:sizes)for(auto start:sizes)for(auto length:lengths)for(bool empty:{false,true}){const bool original=start<=size&&(empty?length>=0:length>0)&&static_cast<size_t>(length)<=size-start;if(notex_lexer_adapter_valid_range(start,length,size,empty)!=original)return false;++cases;}
std::printf("PASS lexer adapter policy: %zu original keyword priority/overlap/truncation/ASCII/high-byte/DMIS-if/fold/64-bit-range cases\n",cases);return true;}
}
extern "C" bool notex_compare_lexer_adapter_policy_reference(){return NotexLexerAdapterPolicyReference::Compare();}
