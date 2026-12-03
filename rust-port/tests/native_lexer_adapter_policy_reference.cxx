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
#define notex_apdl_word original_apdl
#include "notex_reference_lexer_keyword_apdl.inc"
#undef notex_apdl_word
int owned_apdl(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_apdl_body.inc"
}
#define notex_asn1_word original_asn1
#include "notex_reference_lexer_keyword_asn1.inc"
#undef notex_asn1_word
unsigned owned_asn1(StyleContext *context, WordList *const *words)
{
#include "notex_lexer_keyword_asn1_body.inc"
}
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
#define notex_crontab_word original_crontab
#include "notex_reference_lexer_keyword_crontab.inc"
#undef notex_crontab_word
int owned_crontab(WordList *const *words, const char *word) {
#include "notex_lexer_keyword_crontab_body.inc"
}
#define notex_dmap_word original_dmap
#include "notex_reference_lexer_keyword_dmap.inc"
#undef notex_dmap_word
int owned_dmap(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_dmap_body.inc"
}
#define notex_gap_word original_gap
#include "notex_reference_lexer_keyword_gap.inc"
#undef notex_gap_word
int owned_gap(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_gap_body.inc"
}
#define notex_gui4cli_word original_gui4cli
#include "notex_reference_lexer_keyword_gui4cli.inc"
#undef notex_gui4cli_word
int owned_gui4cli(const unsigned char *token, WordList *const *words) {
#include "notex_lexer_keyword_gui4cli_body.inc"
}
#define notex_specman_word original_specman
#include "notex_reference_lexer_keyword_specman.inc"
#undef notex_specman_word
int owned_specman(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_specman_body.inc"
}
#define notex_sorcus_word original_sorcus
#include "notex_reference_lexer_keyword_sorcus.inc"
#undef notex_sorcus_word
int owned_sorcus(StyleContext *context, WordList *const *words)
{
#include "notex_lexer_keyword_sorcus_body.inc"
}
#define notex_sml_word original_sml
#include "notex_reference_lexer_keyword_sml.inc"
#undef notex_sml_word
int owned_sml(WordList *const *words, const unsigned char *token) {
#include "notex_lexer_keyword_sml_body.inc"
}
#define notex_conf_word original_conf
#include "notex_reference_lexer_keyword_conf.inc"
#undef notex_conf_word
int owned_conf(WordList *const *words, const char *word) {
#include "notex_lexer_keyword_conf_body.inc"
}
#define notex_asy_word original_asy
#include "notex_reference_lexer_keyword_asy.inc"
#undef notex_asy_word
int owned_asy(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_asy_body.inc"
}
#define notex_escript_word original_escript
#include "notex_reference_lexer_keyword_escript.inc"
#undef notex_escript_word
int owned_escript(StyleContext *context, WordList *const *words, bool caseSensitive) {
#include "notex_lexer_keyword_escript_body.inc"
}
#define notex_dmis_word original_dmis
#include "notex_reference_lexer_keyword_dmis.inc"
#undef notex_dmis_word
int owned_dmis(StyleContext *context, const WordList *words, bool *ifLine) {
#include "notex_lexer_keyword_dmis_body.inc"
}
#define notex_dmis_fold_delta original_dmis_delta
#include "notex_reference_lexer_keyword_dmis_delta.inc"
#undef notex_dmis_fold_delta
int owned_dmis_delta(const WordList *words, const unsigned char *token) {
#include "notex_lexer_keyword_dmis_delta_body.inc"
}
#define notex_forth_words original_forth
#include "notex_reference_lexer_keyword_forth.inc"
#undef notex_forth_words
unsigned owned_forth(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_forth_body.inc"
}
bool Compare(){size_t cases=0;std::vector<std::string>tokens={"","IF","if","If","iF","word","Word","\xff","\xe3\x81\x82",std::string(130,'a'),std::string(1100,'B')};for(unsigned mask=0;mask<64;++mask)for(const auto&token:tokens)for(int kind=0;kind<18;++kind)for(bool lower:{false,true})for(bool initial:{false,true}){State sa{mask},sb{mask};std::array<WordList,6>wa,wb;std::array<WordList*,6>pa,pb;for(size_t i=0;i<6;++i){wa[i]={&sa,int(i)};wb[i]={&sb,int(i)};pa[i]=&wa[i];pb[i]=&wb[i];}StyleContext a{token},b{token};bool ia=initial,ib=initial;int ra=0,rb=0;unsigned char fa=0,fb=0;
switch(kind){
case 0:ra=original_apdl(&a,pa.data());rb=owned_apdl(&b,pb.data());break;
case 1:ra=original_asn1(&a,pa.data());rb=owned_asn1(&b,pb.data());break;
case 2:ra=original_ave(&a,pa.data());rb=owned_ave(&b,pb.data());break;
case 3:ra=original_avs(&a,pa.data());rb=owned_avs(&b,pb.data());break;
case 4:{const auto x=original_csound(&a,pa.data());const auto y=owned_csound(&b,pb.data());ra=x.style;rb=y.style;fa=x.first;fb=y.first;break;}
case 5:ra=original_crontab(pa.data(),token.c_str());rb=owned_crontab(pb.data(),token.c_str());break;
case 6:ra=original_dmap(&a,pa.data());rb=owned_dmap(&b,pb.data());break;
case 7:ra=original_gap(&a,pa.data());rb=owned_gap(&b,pb.data());break;
case 8:ra=original_gui4cli(reinterpret_cast<const unsigned char*>(token.c_str()),pa.data());rb=owned_gui4cli(reinterpret_cast<const unsigned char*>(token.c_str()),pb.data());break;
case 9:ra=original_specman(&a,pa.data());rb=owned_specman(&b,pb.data());break;
case 10:ra=original_sorcus(&a,pa.data());rb=owned_sorcus(&b,pb.data());break;
case 11:ra=original_sml(pa.data(),reinterpret_cast<const unsigned char*>(token.c_str()));rb=owned_sml(pb.data(),reinterpret_cast<const unsigned char*>(token.c_str()));break;
case 12:ra=original_conf(pa.data(),token.c_str());rb=owned_conf(pb.data(),token.c_str());break;
case 13:ra=original_asy(&a,pa.data());rb=owned_asy(&b,pb.data());break;
case 14:ra=original_escript(&a,pa.data(),lower);rb=owned_escript(&b,pb.data(),lower);break;
case 15:ra=original_dmis(&a,wa.data(),&ia);rb=owned_dmis(&b,wb.data(),&ib);break;
case 16:ra=original_dmis_delta(wa.data(),reinterpret_cast<const unsigned char*>(token.c_str()));rb=owned_dmis_delta(wb.data(),reinterpret_cast<const unsigned char*>(token.c_str()));break;
case 17:ra=original_forth(&a,pa.data());rb=owned_forth(&b,pb.data());break;
}if(ra!=rb||fa!=fb||ia!=ib||sa.calls!=sb.calls){std::fprintf(stderr,"lexer keyword mismatch mask=%u kind=%d case=%d initial=%d token=%zu result=%d/%d flags=%d/%d calls=%zu/%zu\n",mask,kind,lower,initial,token.size(),ra,rb,ia,ib,sa.calls.size(),sb.calls.size());return false;}++cases;}
const std::array<size_t,10>sizes={0,1,2,15,255,65535,2147483647ULL,4294967295ULL,9223372036854775807ULL,SIZE_MAX};const std::array<ptrdiff_t,12>lengths={PTRDIFF_MIN,-4294967296LL,-2147483648LL,-1,0,1,2,16,2147483647LL,4294967296LL,PTRDIFF_MAX-1,PTRDIFF_MAX};for(auto size:sizes)for(auto start:sizes)for(auto length:lengths)for(bool empty:{false,true}){const bool original=start<=size&&(empty?length>=0:length>0)&&static_cast<size_t>(length)<=size-start;if(notex_lexer_adapter_valid_range(start,length,size,empty)!=original)return false;++cases;}
std::printf("PASS lexer adapter policy: %zu original keyword priority/overlap/truncation/ASCII/high-byte/DMIS-if/fold/64-bit-range cases\n",cases);return true;}
}
extern "C" bool notex_compare_lexer_adapter_policy_reference(){return NotexLexerAdapterPolicyReference::Compare();}
