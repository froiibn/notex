#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string_view>
#include <vector>
#include "../../scintilla/src/Position.h"
#include "../engine/scintilla_line_wrap_ffi.h"
#include "../engine/scintilla_ffi_exceptions.h"
#include "notex_wrap_adapter_ffi.h"
namespace NotexWrapAdapterFixture{
static bool discardTrue=false;
namespace Original{
#include "wrap_adapter_fixture.inc"
#include "notex_reference_wrap_adapter.inc"
}
namespace Port{
#include "wrap_adapter_fixture.inc"
#include "notex_wrap_adapter.inc"
}
#define CHECK(x)do{if(!(x)){std::fprintf(stderr,"wrap adapter line %d: %s\n",__LINE__,#x);return false;}}while(0)
static bool Run(){int cases=0;uint64_t seed=6733;auto next=[&](){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;};
for(int sample=0;sample<24000;sample++){
 Original::LineLayout a;Port::LineLayout b;Original::Document da;Port::Document db;
 size_t n=next()%129;da.dbcsCodePage=db.dbcsCodePage=sample%2?65001:932;da.start=db.start=sample%3?sample*17:ptrdiff_t(1LL<<35);da.len=db.len=n;
 da.trace.reserve(2000);db.trace.reserve(2000);
 a.chars=std::make_unique<char[]>(n+1);b.chars=std::make_unique<char[]>(n+1);a.styles=std::make_unique<unsigned char[]>(n+1);b.styles=std::make_unique<unsigned char[]>(n+1);
 double x=0;for(size_t i=0;i<=n;i++){a.positions.push_back(x);b.positions.push_back(x);x+=1+double(next()%30)/4.;a.chars[i]=b.chars[i]=next()%4?'a':' ';a.styles[i]=b.styles[i]=next()%4;}
 a.numCharsInLine=b.numCharsInLine=n;a.wrapIndent=b.wrapIndent=double(next()%8)/4.;a.failAfter=b.failAfter=sample%5==0?int(next()%7):-1;discardTrue=sample%3==0;
 int mode=sample%4;double width=2+double(next()%100)/4.;bool ea=false,eb=false;
 try{a.WrapLine(&da,da.start,static_cast<Original::Wrap>(mode),width);}catch(const std::runtime_error&){ea=true;}
 try{b.WrapLine(&db,db.start,static_cast<Port::Wrap>(mode),width);}catch(const std::runtime_error&){eb=true;}
 CHECK(ea==eb&&a.lines==b.lines&&a.starts==b.starts&&da.trace==db.trace);cases++;
}
std::printf("Wrap adapter: %d native-controller trace/fault cases\n",cases);return true;
}
}
extern "C" bool notex_compare_wrap_adapter_reference(){try{return NotexWrapAdapterFixture::Run();}catch(...){return false;}}
