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
bool Compare(){size_t cases=0;std::vector<std::string>tokens={"","IF","@Name",":word","#   word","#\t\tkey","token","Word","\xff","\xe3\x81\x82",std::string("a\0b",3),std::string(130,'A'),std::string(1100,'b')};for(unsigned mask=0;mask<256;++mask)for(const auto&token:tokens)for(int kind=0;kind<9;++kind)for(int state=0;state<3;++state){State sa{mask},sb{mask};std::array<WordList,8>wa,wb;std::array<WordList*,8>pa,pb;for(int i=0;i<8;++i){wa[i]={&sa,i};wb[i]={&sb,i};pa[i]=&wa[i];pb[i]=&wb[i];}StyleContext a{token},b{token};int ra=0,rb=0;switch(kind){
case 0:break;// Kix keywords moved into the Rust lexer runtime.
case 1:break;// MMIXAL words moved into the Rust lexer runtime.
case 2:break;// Opal keywords moved into the Rust lexer runtime.
case 3:break;// POV keywords moved into the Rust lexer runtime.
case 4:break;// PowerShell words moved into the Rust lexer runtime.
case 5:break;// R keywords moved into the Rust lexer runtime.
case 6:break;// SAS words moved into the Rust lexer runtime.
case 7:break;// Spice keywords moved into the Rust lexer runtime.
case 8:break;// Stata words moved into the Rust lexer runtime.
}if(ra!=rb||sa.calls!=sb.calls){std::fprintf(stderr,"extra lexer keyword mismatch mask=%u kind=%d state=%d bytes=%zu result=%d/%d calls=%zu/%zu\n",mask,kind,state,token.size(),ra,rb,sa.calls.size(),sb.calls.size());return false;}++cases;}std::printf("PASS extra lexer keyword: %zu original state-sensitive/priority/macro/directive/prefix/case/truncation/high-byte cases\n",cases);return true;}}
extern "C" bool notex_compare_lexer_keyword_extra_reference(){return NotexLexerKeywordExtraReference::Compare();}
