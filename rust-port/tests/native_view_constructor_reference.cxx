#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <limits>
#include <map>
#include <memory>
#include <new>
#include <numeric>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/src/Geometry.h"
#include "../../scintilla/include/Scintilla.h"
#include "../../scintilla/src/Platform.h"
#include "../../scintilla/src/Style.h"
#include "view_constructor_ffi.h"

#ifdef NOTEX_VIEW_CONSTRUCTOR_ALLOCATION_TEST
namespace NotexViewCtorAlloc {
static bool enabled=false;static int fail=-1,attempts=0,live=0;
static std::array<size_t,4096> sizes{};static std::array<void*,4096> pointers{};
}
void* operator new(size_t n){using namespace NotexViewCtorAlloc;
 if(enabled){if(attempts<4096)sizes[attempts]=n;if(attempts++==fail)throw std::bad_alloc();}
 void*p=std::malloc(n?n:1);if(!p)throw std::bad_alloc();
 if(enabled){for(void*&slot:pointers)if(!slot){slot=p;++live;break;}}return p;
}
void operator delete(void*p)noexcept{using namespace NotexViewCtorAlloc;for(void*&slot:pointers)if(slot==p&&p){slot=nullptr;--live;break;}std::free(p);}
void operator delete(void*p,size_t)noexcept{operator delete(p);}
void*operator new[](size_t n){return operator new(n);}
void operator delete[](void*p)noexcept{operator delete(p);}
void operator delete[](void*p,size_t)noexcept{operator delete(p);}
#endif

namespace NotexViewConstructorFixture {
struct Fault{int row;};
static std::vector<int> events;
static int failRow=-1,failSdk=-1,sdkCount=0;
static unsigned theme=17;
static void StatementTouch(int row){events.push_back(row+100);if(row==failRow)throw Fault{row};}
static void SdkTouch(int op){events.push_back(op);if(sdkCount++==failSdk)throw Fault{op};}
namespace Original {
#include "notex_view_constructor_fixture_base.inc"
#include "notex_view_constructor_fixture_helpers.inc"
#include "notex_reference_view_constructor.inc"
#include "notex_reference_view_constructor_initialize.inc"
}
namespace Port {
#include "notex_view_constructor_fixture_base.inc"
#include "notex_view_constructor_fixture_helpers.inc"
#include "notex_view_constructor.inc"
void ViewStyle::Initialize(){
#include "notex_view_constructor_fixture_callback.inc"
}
}
#define CHECK(x) do{if(!(x)){std::fprintf(stderr,"view ctor mismatch line %d: %s\n",__LINE__,#x);return false;}}while(0)
template<class A,class B>static bool Same(const A&a,const B&b){
#include "notex_view_constructor_compare_fields.inc"
CHECK(a.localeName==b.localeName);CHECK(a.theEdge.column==b.theEdge.column&&a.theEdge.colour==b.theEdge.colour);
CHECK(a.elementColours==b.elementColours&&a.elementBaseColours==b.elementBaseColours&&a.elementAllowsTranslucent==b.elementAllowsTranslucent);
CHECK(a.styles.size()==b.styles.size()&&a.markers.size()==b.markers.size()&&a.indicators.size()==b.indicators.size()&&a.ms.size()==b.ms.size());
CHECK(a.theMultiEdge.empty()&&b.theMultiEdge.empty());
for(size_t i=0;i<a.styles.size();i++){const auto&x=a.styles[i];const auto&y=b.styles[i];
CHECK((!x.fontName)==(!y.fontName));if(x.fontName)CHECK(std::strcmp(x.fontName,y.fontName)==0);
CHECK(x.size==y.size&&x.weight==y.weight&&x.stretch==y.stretch&&x.italic==y.italic&&x.characterSet==y.characterSet&&x.extraFontFlag==y.extraFontFlag&&x.checkMonospaced==y.checkMonospaced);
CHECK(x.ascent==y.ascent&&x.descent==y.descent&&x.capitalHeight==y.capitalHeight&&x.aveCharWidth==y.aveCharWidth&&x.monospaceCharacterWidth==y.monospaceCharacterWidth&&x.spaceWidth==y.spaceWidth&&x.monospaceASCII==y.monospaceASCII&&x.sizeZoomed==y.sizeZoomed);
CHECK(x.fore==y.fore&&x.back==y.back&&x.eolFilled==y.eolFilled&&x.underline==y.underline&&int(x.caseForce)==int(y.caseForce)&&x.visible==y.visible&&x.changeable==y.changeable&&x.hotspot==y.hotspot);
CHECK(!x.font&&!y.font&&std::memcmp(x.invisibleRepresentation,y.invisibleRepresentation,sizeof(x.invisibleRepresentation))==0);}
for(size_t i=0;i<a.indicators.size();i++){const auto&x=a.indicators[i];const auto&y=b.indicators[i];CHECK(x.sacNormal.style==y.sacNormal.style&&x.sacNormal.fore==y.sacNormal.fore&&x.sacHover.style==y.sacHover.style&&x.sacHover.fore==y.sacHover.fore&&x.under==y.under&&x.fillAlpha==y.fillAlpha&&x.outlineAlpha==y.outlineAlpha&&x.attributes==y.attributes&&x.strokeWidth==y.strokeWidth);}
for(size_t i=0;i<a.markers.size();i++){const auto&x=a.markers[i];const auto&y=b.markers[i];CHECK(x.markType==y.markType&&x.fore==y.fore&&x.back==y.back&&x.backSelected==y.backSelected&&x.layer==y.layer&&x.alpha==y.alpha&&x.strokeWidth==y.strokeWidth&&!x.pxpm&&!y.pxpm&&!x.image&&!y.image&&!x.customDraw&&!y.customDraw);}
for(size_t i=0;i<a.ms.size();i++){const auto&x=a.ms[i];const auto&y=b.ms[i];CHECK(x.style==y.style&&x.back==y.back&&x.width==y.width&&x.mask==y.mask&&x.sensitive==y.sensitive&&x.cursor==y.cursor);}
CHECK(a.selection.visible==b.selection.visible&&a.selection.layer==b.selection.layer&&a.selection.eolFilled==b.selection.eolFilled);
CHECK(a.caret.style==b.caret.style&&a.caret.width==b.caret.width);CHECK(a.caretLine.layer==b.caretLine.layer&&a.caretLine.alwaysShow==b.caretLine.alwaysShow&&a.caretLine.subLine==b.caretLine.subLine&&a.caretLine.frame==b.caretLine.frame);
CHECK(a.foldmarginColour==b.foldmarginColour&&a.foldmarginHighlightColour==b.foldmarginHighlightColour);
CHECK(a.wrap.state==b.wrap.state&&a.wrap.visualFlags==b.wrap.visualFlags&&a.wrap.visualFlagsLocation==b.wrap.visualFlagsLocation&&a.wrap.visualStartIndent==b.wrap.visualStartIndent&&a.wrap.indentMode==b.wrap.indentMode);return true;}
static void Reset(){events.clear();sdkCount=0;failRow=failSdk=-1;}
static bool Run(){int count=0;
for(bool inside:{false,true})for(double width:{-3.125,0.0,7.25,1024.5}){
 size_t step=0;NotexViewCtorValue value{};int op;bool tab=false,margin=false;
 while((op=notex_view_constructor_next(&step,&value))>=0){
  if(op==100)value.x=width;
  if(op==35){CHECK(value.x==width*8.0);tab=true;}
  if(op==101)value.values[0]=inside;
  if(op==102){CHECK(inside);value.values[0]=713;}
  if(op==103){CHECK(!inside);value.values[0]=-319;}
  if(op==62){CHECK(value.values[0]==(inside?713:-319));margin=true;}
 }CHECK(tab&&margin);count++;
}
for(unsigned colour:{0U,17U,127U,255U}){theme=colour;for(size_t size:{size_t(34),size_t(64),size_t(256),size_t(512)}){
Reset();Original::ViewStyle b(size);auto initial=events;Reset();Port::ViewStyle a(size);CHECK(events==initial);CHECK(Same(a,b));count++;
for(int row=-1;row<89;row++){Reset();Original::ViewStyle x(size);Port::ViewStyle y(size);x.leftMarginWidth=y.leftMarginWidth=713;x.rightMarginWidth=y.rightMarginWidth=319;x.spaceWidth=y.spaceWidth=13.25;x.localeName=y.localeName="modified";x.styles[32].fore=y.styles[32].fore=Scintilla::Internal::ColourRGBA(718);
Reset();failRow=row;int ex=-999;try{x.Initialize();}catch(Fault f){ex=f.row;}auto trace=events;Reset();failRow=row;int ey=-999;try{y.Initialize();}catch(Fault f){ey=f.row;}CHECK(ex==ey&&events==trace);CHECK(Same(y,x));count++;}
for(int fault=0;fault<6;fault++){Reset();failSdk=fault;int ex=-999;try{Original::ViewStyle x(size);}catch(Fault f){ex=f.row;}auto trace=events;Reset();failSdk=fault;int ey=-999;try{Port::ViewStyle y(size);}catch(Fault f){ey=f.row;}CHECK(ex==ey&&trace==events);count++;}
}}
#ifdef NOTEX_VIEW_CONSTRUCTOR_ALLOCATION_TEST
 events.reserve(4096);theme=17;
 for(size_t size:{size_t(34),size_t(256),size_t(512)}){
  int limit=1;
  for(int fault=-1;fault<=limit;++fault){
   using namespace NotexViewCtorAlloc;Reset();attempts=live=0;fail=fault;enabled=true;bool xfail=false;
   try{Original::ViewStyle x(size);}catch(const std::bad_alloc&){xfail=true;}enabled=false;
   CHECK(live==0);int n=attempts;auto oldSizes=sizes;auto trace=events;
   Reset();attempts=live=0;fail=fault;enabled=true;bool yfail=false;
   try{Port::ViewStyle y(size);}catch(const std::bad_alloc&){yfail=true;}enabled=false;
   CHECK(live==0&&xfail==yfail&&attempts==n&&trace==events);
   for(int j=0;j<n;++j)CHECK(sizes[j]==oldSizes[j]);if(fault==-1)limit=n;count++;
  }
 }
#endif
Reset();std::printf("ViewStyle ctor: %d genuine state/statement-prefix/SDK-fault cases\n",count);return true;}
}
extern "C" bool notex_compare_view_constructor_reference(){try{return NotexViewConstructorFixture::Run();}catch(...){return false;}}
