#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "notex_derived_lexer_properties_ffi.h"
using Sci_Position=ptrdiff_t;
namespace DerivedTrace{
struct Event{int operation,id,unwind;bool flag;std::string text;bool operator==(const Event&o)const{return operation==o.operation&&id==o.id&&unwind==o.unwind&&flag==o.flag&&text==o.text;}};
struct Trace{std::vector<Event>events;int fail=-1;bool propertyChanged=false;};
thread_local Trace*active=nullptr;
void hit(int operation,int id,const char*text,bool canThrow,bool flag=false){if(!active)return;active->events.push_back({operation,id,std::uncaught_exceptions(),flag,text?text:""});if(canThrow&&active->fail==static_cast<int>(active->events.size())-1)throw std::runtime_error("derived injected failure");}
}
struct DerivedWordList{
 int id=900;std::string value;bool kwAbridged=false,kwHasSection=false;
 DerivedWordList()noexcept{DerivedTrace::hit(2,id,nullptr,false);}
 ~DerivedWordList(){DerivedTrace::hit(9,id,nullptr,false);}
 void initial(unsigned seed,int id_){id=id_;value=seed%3==0?"":seed%3==1?"one two":"ABC";kwAbridged=seed&1;kwHasSection=seed&2;}
 std::string state()const{return value+"|"+std::to_string(kwAbridged)+std::to_string(kwHasSection);}
 bool Set(const char*text,bool lower=false){DerivedTrace::hit(1,id,text,true,lower);std::string next=text?text:"";if(lower)for(char&c:next)if(c>='A'&&c<='Z')c=static_cast<char>(c-'A'+'a');const bool changed=value!=next;value=next;return changed;}
 void Clear()noexcept{DerivedTrace::hit(5,id,nullptr,false);value.clear();}
 operator bool()const noexcept{DerivedTrace::hit(6,id,nullptr,false);return !value.empty();}
 bool operator!=(const DerivedWordList&other)const noexcept{DerivedTrace::hit(4,id,nullptr,false);return value!=other.value;}
};
struct DerivedOptions{std::string value;};
struct DerivedPropertySetter{bool PropertySet(DerivedOptions*options,const char*key,const char*value){DerivedTrace::hit(7,0,key,true);if(DerivedTrace::active->propertyChanged)options->value=std::string(key)+"="+value;return DerivedTrace::active->propertyChanged;}};
template<class Original,class Port,class Invoke>int DerivedRun(unsigned profile,bool word,bool unsafeNegative,Invoke invoke){
 for(unsigned seed=0;seed<4;seed++)for(int index=-2;index<=11;index++)for(const char*value:{"","one two","Two ONE","abc~def section:","0","false"})for(const char*key:{"fold","lexer.edifact.highlight.un.all","unknown"})for(int fail=-1;fail<6;fail++){
  if(unsafeNegative&&index<0)continue;
  Original a;
  Port b;
  a.initial(seed);
  b.initial(seed);
  DerivedTrace::Trace ta,tb;
  ta.fail=tb.fail=fail;
  ta.propertyChanged=tb.propertyChanged=seed&1;
  int ea=0,eb=0;
  Sci_Position ra=-777,rb=-777;
  DerivedTrace::active=&ta;try{ra=invoke(a,index,key,value);}catch(const std::runtime_error&e){ea=std::string(e.what())=="derived injected failure"?1:2;}DerivedTrace::active=&tb;try{rb=invoke(b,index,key,value);}catch(const std::runtime_error&e){eb=std::string(e.what())=="derived injected failure"?1:2;}DerivedTrace::active=nullptr;
  if(ea!=eb||ra!=rb||a.state()!=b.state()||ta.events!=tb.events){std::fprintf(stderr,"derived profile%u word%d seed%u index%d key%s value%s fail%d exception%d/%d result%lld/%lld events%zu/%zu\n",profile,word,seed,index,key,value,fail,ea,eb,static_cast<long long>(ra),static_cast<long long>(rb),ta.events.size(),tb.events.size());return 1;}
 }
 if(unsafeNegative){Port b;b.initial(0);DerivedTrace::Trace trace;DerivedTrace::active=&trace;const auto result=invoke(b,-1,"fold","one");DerivedTrace::active=nullptr;if(result!=-1||!trace.events.empty())return 2;}
 return 0;
}
#include "notex_derived_properties_profiles.inc"
extern "C" int notex_compare_lexer_derived_properties_reference(){return NotexRunDerivedProfiles();}
