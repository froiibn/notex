#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <memory>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "../../scintilla/include/Scintilla.h"
#include "../../scintilla/include/Sci_Position.h"
#include "../../lexilla/include/SciLexer.h"
#include "notex_lexer_tail_controllers_ffi.h"
#include "notex_native_lexer_policy_ffi.h"
namespace NotexLexerTailFixture{
struct Event{int op;std::vector<int64_t>values;bool operator==(const Event&o)const{return op==o.op&&values==o.values;}};
static std::vector<Event>trace;static int fail=-1;static unsigned scenario=0;
static ptrdiff_t documentSize=1024,previousLine=0,linePosition=0;static int lineState=0;static const char*propertyText=nullptr;
struct Fault{};
static void Log(int op,std::vector<int64_t>values={},bool throws=true){trace.push_back({op,std::move(values)});if(throws&&int(trace.size())==fail)throw Fault{};}
static uint64_t Hash(const char*s){uint64_t n=0;if(s)while(*s)n=n*131+static_cast<unsigned char>(*s++);return n;}
struct Case{const char*name;void(*original)(size_t,ptrdiff_t,int);void(*port)(size_t,ptrdiff_t,int);};
#include "lexer_tail_cases.inc"
#include "lexer_tail_flag_cases.inc"
#define CHECK(x)do{if(!(x)){std::fprintf(stderr,"lexer tail mismatch %s scenario%u fail%d line%d: %s\n",item.name,scenario,fail,__LINE__,#x);return false;}}while(0)
static bool Run(){int count=0;trace.reserve(2048);SearchResultMarkings markings{};char address[100];
 for(const auto&item:cases)for(scenario=0;scenario<1024;scenario++){
  size_t start=(scenario%11==0)?2048:scenario%17;ptrdiff_t length=scenario%13==0?-1:scenario%7==0?0:scenario%97;int initial=scenario%40;
  if(scenario%31==0){start=(size_t(1)<<34)+scenario;length=(ptrdiff_t(1)<<32)+scenario;documentSize=ptrdiff_t(1)<<36;}else documentSize=scenario%19==0?0:1024;previousLine=scenario%3?scenario%8:0;linePosition=scenario%17==0?-1:scenario%23;lineState=int(scenario%19)-5;
  markings._markings=scenario%2?reinterpret_cast<decltype(markings._markings)>(uintptr_t(1)):nullptr;
  std::snprintf(address,sizeof address,"%p",static_cast<void*>(&markings));propertyText=scenario%5==0?nullptr:scenario%5==1?"":scenario%5==2?"invalid":address;
  for(int f:{-1,1,3,5,8}){fail=f;trace.clear();bool a=false;try{item.original(start,length,initial);}catch(Fault){a=true;}auto old=trace;trace.clear();bool b=false;try{item.port(start,length,initial);}catch(Fault){b=true;}
   CHECK(a==b&&trace==old);count++;
  }
 }
 fail=-1;if(!ExhaustiveFlags(count))return false;std::printf("Lexer N-Z tail: %d original entry-point state/order/fault cases (%zu methods)\n",count,std::size(cases));return true;
}
}
extern "C" bool notex_compare_lexer_tail_reference(){try{return NotexLexerTailFixture::Run();}catch(...){return false;}}
