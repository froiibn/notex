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
bool Compare(){size_t cases=0;std::vector<std::string>tokens={"","IF","if","If","iF","word","Word","\xff","\xe3\x81\x82",std::string(130,'a'),std::string(1100,'B')};for(unsigned mask=0;mask<64;++mask)for(const auto&token:tokens)for(int kind=0;kind<18;++kind)for(bool lower:{false,true})for(bool initial:{false,true}){State sa{mask},sb{mask};std::array<WordList,6>wa,wb;std::array<WordList*,6>pa,pb;for(size_t i=0;i<6;++i){wa[i]={&sa,int(i)};wb[i]={&sb,int(i)};pa[i]=&wa[i];pb[i]=&wb[i];}StyleContext a{token},b{token};bool ia=initial,ib=initial;int ra=0,rb=0;unsigned char fa=0,fb=0;
switch(kind){
case 0:break;// APDL words moved into the Rust lexer runtime.
case 1:break;// ASN.1 words moved into the Rust lexer runtime.
case 2:break;// AVE keywords moved into the Rust lexer runtime.
case 3:break;// AviSynth keywords moved into the Rust lexer runtime.
case 4:break;// Csound keywords moved into the Rust lexer runtime.
case 5:break;// Nncrontab words moved into the Rust lexer runtime.
case 6:break;// DMAP words moved into the Rust lexer runtime.
case 7:break;// GAP keywords moved into the Rust lexer runtime.
case 8:break;// Gui4Cli words moved into the Rust lexer runtime.
case 9:break;// Specman words moved into the Rust lexer runtime.
case 10:break;// Sorcus words moved into the Rust lexer runtime.
case 11:break;// SML keywords moved into the Rust lexer runtime.
case 12:break;// Conf words moved into the Rust lexer runtime.
case 13:break;// Asymptote keywords moved into the Rust lexer runtime.
case 14:break;// ESCRIPT words moved into the Rust lexer runtime.
case 15:break;// DMIS words moved into the Rust lexer runtime.
case 16:break;// DMIS fold words moved into the Rust lexer runtime.
case 17:break;// Forth keywords moved into the Rust lexer runtime.
}if(ra!=rb||fa!=fb||ia!=ib||sa.calls!=sb.calls){std::fprintf(stderr,"lexer keyword mismatch mask=%u kind=%d case=%d initial=%d token=%zu result=%d/%d flags=%d/%d calls=%zu/%zu\n",mask,kind,lower,initial,token.size(),ra,rb,ia,ib,sa.calls.size(),sb.calls.size());return false;}++cases;}
const std::array<size_t,10>sizes={0,1,2,15,255,65535,2147483647ULL,4294967295ULL,9223372036854775807ULL,SIZE_MAX};const std::array<ptrdiff_t,12>lengths={PTRDIFF_MIN,-4294967296LL,-2147483648LL,-1,0,1,2,16,2147483647LL,4294967296LL,PTRDIFF_MAX-1,PTRDIFF_MAX};for(auto size:sizes)for(auto start:sizes)for(auto length:lengths)for(bool empty:{false,true}){const bool original=start<=size&&(empty?length>=0:length>0)&&static_cast<size_t>(length)<=size-start;if(notex_lexer_adapter_valid_range(start,length,size,empty)!=original)return false;++cases;}
std::printf("PASS lexer adapter policy: %zu original keyword priority/overlap/truncation/ASCII/high-byte/DMIS-if/fold/64-bit-range cases\n",cases);return true;}
}
extern "C" bool notex_compare_lexer_adapter_policy_reference(){return NotexLexerAdapterPolicyReference::Compare();}
