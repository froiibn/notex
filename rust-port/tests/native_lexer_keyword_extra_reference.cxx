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
#include "notex_lexer_keyword_extra_ffi.h"
namespace NotexLexerKeywordExtraReference{
struct State{unsigned int mask;std::vector<std::pair<int,std::string>>calls;};struct WordList{State*state;int slot;bool InList(const char*word)const noexcept{state->calls.emplace_back(slot,word);return (state->mask&(1u<<slot))!=0;}};
struct StyleContext{std::string token;void GetCurrent(char*out,size_t count){const auto n=std::min(count-1,token.size());std::memcpy(out,token.data(),n);out[n]=0;}void GetCurrentLowered(char*out,size_t count){GetCurrent(out,count);for(char*p=out;*p;++p)if(*p>='A'&&*p<='Z')*p+='a'-'A';}};
#define notex_mmix_word original_mmix
#include "notex_reference_lexer_keyword_extra_mmix.inc"
#undef notex_mmix_word
int owned_mmix(StyleContext *context, WordList *const *words, bool opcode) {
#include "notex_lexer_keyword_extra_mmix_body.inc"
}
#define notex_powershell_keyword original_powershell
#include "notex_reference_lexer_keyword_extra_powershell.inc"
#undef notex_powershell_keyword
int owned_powershell(StyleContext *context, WordList *words[], int start, int end, int skip) {
#include "notex_lexer_keyword_extra_powershell_body.inc"
}
#define notex_sas_word original_sas
#include "notex_reference_lexer_keyword_extra_sas.inc"
#undef notex_sas_word
int owned_sas(StyleContext *context, WordList *const *words, int state) {
#include "notex_lexer_keyword_extra_sas_body.inc"
}
#define notex_stata_word original_stata
#include "notex_reference_lexer_keyword_extra_stata.inc"
#undef notex_stata_word
int owned_stata(StyleContext *context, WordList *const *words) {
#include "notex_lexer_keyword_extra_stata_body.inc"
}
bool Compare(){size_t cases=0;std::vector<std::string>tokens={"","IF","@Name",":word","#   word","#\t\tkey","token","Word","\xff","\xe3\x81\x82",std::string("a\0b",3),std::string(130,'A'),std::string(1100,'b')};for(unsigned mask=0;mask<256;++mask)for(const auto&token:tokens)for(int kind=0;kind<9;++kind)for(int state=0;state<3;++state){State sa{mask},sb{mask};std::array<WordList,8>wa,wb;std::array<WordList*,8>pa,pb;for(int i=0;i<8;++i){wa[i]={&sa,i};wb[i]={&sb,i};pa[i]=&wa[i];pb[i]=&wb[i];}StyleContext a{token},b{token};int ra=0,rb=0;switch(kind){
case 0:break;// Kix keywords moved into the Rust lexer runtime.
case 1:ra=original_mmix(&a,pa.data(),state!=0);rb=owned_mmix(&b,pb.data(),state!=0);break;
case 2:break;// Opal keywords moved into the Rust lexer runtime.
case 3:break;// POV keywords moved into the Rust lexer runtime.
case 4:ra=original_powershell(&a,pa.data(),state,8-state,state);rb=owned_powershell(&b,pb.data(),state,8-state,state);break;
case 5:break;// R keywords moved into the Rust lexer runtime.
case 6:ra=original_sas(&a,pa.data(),state==0?SCE_SAS_MACRO:state==1?SCE_SAS_STATEMENT:SCE_SAS_MACRO_KEYWORD);rb=owned_sas(&b,pb.data(),state==0?SCE_SAS_MACRO:state==1?SCE_SAS_STATEMENT:SCE_SAS_MACRO_KEYWORD);break;
case 7:break;// Spice keywords moved into the Rust lexer runtime.
case 8:ra=original_stata(&a,pa.data());rb=owned_stata(&b,pb.data());break;
}if(ra!=rb||sa.calls!=sb.calls){std::fprintf(stderr,"extra lexer keyword mismatch mask=%u kind=%d state=%d bytes=%zu result=%d/%d calls=%zu/%zu\n",mask,kind,state,token.size(),ra,rb,sa.calls.size(),sb.calls.size());return false;}++cases;}std::printf("PASS extra lexer keyword: %zu original state-sensitive/priority/macro/directive/prefix/case/truncation/high-byte cases\n",cases);return true;}}
extern "C" bool notex_compare_lexer_keyword_extra_reference(){return NotexLexerKeywordExtraReference::Compare();}
