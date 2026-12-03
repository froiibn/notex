#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iterator>
#include <limits>
#include <string>
#include <string_view>
#include <vector>
#include "../../scintilla/include/Scintilla.h"
#include "notex_lexer_getter_residual_ffi.h"
#include "notex_native_lexer_policy_ffi.h"
namespace NotexLexerGetterFixture{
struct Fault{int operation;};static std::vector<std::array<ptrdiff_t,2>>events;
namespace Original{
#include "lexer_getter_fixture.inc"
}
namespace Port{
#define NOTEX_GETTER_PORT
#include "lexer_getter_fixture.inc"
#undef NOTEX_GETTER_PORT
}
#define CHECK(x)do{if(!(x)){std::fprintf(stderr,"lexer getter mismatch line%d: %s\n",__LINE__,#x);return false;}}while(0)
static bool Text(const char*a,const char*b){return (!a&&!b)||(a&&b&&std::strcmp(a,b)==0);}
static bool Run(){int count=0;events.reserve(100);uint64_t seed=9743;auto next=[&](){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;};
 const std::array<ptrdiff_t,9>values{-1,0,1,17,1024,ptrdiff_t(1LL<<34),std::numeric_limits<ptrdiff_t>::max()-1,std::numeric_limits<ptrdiff_t>::max(),std::numeric_limits<ptrdiff_t>::min()};
 for(size_t start: {size_t(0),size_t(1),size_t(17),size_t(1ULL<<34),size_t(-1)})for(ptrdiff_t length:values)for(ptrdiff_t first:values)for(ptrdiff_t second:values)for(int fault:{-1,0,1}){
  Original::Accessor a;Port::Accessor b;a.lengths=b.lengths={first,second};a.failQuery=b.failQuery=fault;
  events.clear();bool x=false;int ex=0;try{x=Original::Valid(start,length,a);}catch(Fault f){ex=f.operation;}auto trace=events;
  events.clear();bool y=false;int ey=0;try{y=Port::Valid(start,length,b);}catch(Fault f){ey=f.operation;}
  CHECK(x==y&&ex==ey&&trace==events&&a.queries==b.queries);CHECK(Original::IsValidRange(start,length,size_t(first))==Port::IsValidRange(start,length,size_t(first)));
  CHECK(Original::ValidRange(start,length,first)==Port::ValidRange(start,length,first));count++;
 }
 for(int byte=0;byte<256;byte++)for(ptrdiff_t length:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(2),ptrdiff_t(1LL<<34)})for(bool fault:{false,true}){
  Original::Accessor a;Port::Accessor b;a.text[7]=b.text[7]=static_cast<char>(byte);a.failRead=b.failRead=fault;
  events.clear();bool x=false;int ex=0;try{x=Original::IsComment(a,7,length);}catch(Fault f){ex=f.operation;}auto trace=events;
  events.clear();bool y=false;int ey=0;try{y=Port::IsComment(b,7,length);}catch(Fault f){ey=f.operation;}
  CHECK(x==y&&ex==ey&&trace==events&&a.reads==b.reads);
  a.indentLength=b.indentLength=length;events.clear();int ix=-1;ex=0;try{ix=Original::notex_vb_indent(&a,7);}catch(Fault f){ex=f.operation;}trace=events;
  events.clear();int iy=-1;ey=0;try{iy=Port::notex_vb_indent(&b,7);}catch(Fault f){ey=f.operation;}
  CHECK(ix==iy&&ex==ey&&trace==events);count++;
 }
 for(int flags=0;flags<4;flags++)for(const char*name:{"fold","lexer.edifact.highlight.un.all","FOLD","fold ","","lexer.edifact.highlight.un.allX","\x80"})for(size_t initial:{size_t(0),size_t(7),size_t(128),size_t(4096)}){
  Original::Edifact a;Port::Edifact b;a.fold=b.fold=flags&1;a.highlightAllUN=b.highlightAllUN=flags&2;a.propertyValue=b.propertyValue=std::string(initial,'x');a.propertyValue.reserve(8192);b.propertyValue.reserve(8192);
  CHECK(Text(a.DescribeProperty(name),b.DescribeProperty(name)));const char*x=a.PropertyGet(name);const char*y=b.PropertyGet(name);CHECK(Text(x,y)&&a.propertyValue==b.propertyValue&&a.propertyValue.capacity()==b.propertyValue.capacity()&&x==a.propertyValue.c_str()&&y==b.propertyValue.c_str());
  Original::X12 c;Port::X12 d;CHECK(Text(c.DescribeProperty(name),d.DescribeProperty(name)));count++;
 }
 Original::Verilog a;Port::Verilog b;
 for(int n=0;n<100000;n++){
  int style=static_cast<int>(next());events.clear();int x=a.StyleFromSubStyle(style);auto trace=events;events.clear();int y=b.StyleFromSubStyle(style);CHECK(x==y&&trace==events&&Original::Verilog::MaskActive(style)==Port::Verilog::MaskActive(style));count++;
 }
 for(int sample=0;sample<2048;sample++){
  for(size_t i=0;i<std::size(Original::lexicalClasses);i++)Original::lexicalClasses[i].value=Port::lexicalClasses[i].value=sample%3==0?-int(next()%10000):int(next()%64)-17;
  Original::VisualProlog a;Port::VisualProlog b;CHECK(a.NamedStyles()==b.NamedStyles());
  for(int style=-20;style<70;style++){
   auto x=Original::getLexicalClass(style);auto y=Port::getLexicalClass(style);CHECK(x.value==y.value&&Text(x.name,y.name)&&Text(x.tags,y.tags)&&Text(x.description,y.description));
  }count++;
 }
 std::printf("Lexer getter: %d original range/metadata/comment/state/fault cases\n",count);return true;
}
}
extern "C" bool notex_compare_lexer_getter_reference(){try{return NotexLexerGetterFixture::Run();}catch(...){return false;}}
