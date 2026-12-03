#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortIndicatorRect{
#include "edit_view_indicator_rect_fixture.inc"
#include "../engine/scintilla_edit_view_indicator_rect_native.inc"
#include "../engine/scintilla_edit_view_indicator_rect_methods.inc"
}
namespace OriginalIndicatorRect{
#include "edit_view_indicator_rect_fixture.inc"
#include "notex_reference_edit_view_indicator_rect.inc"
}
namespace{
template<typename Rect>bool Rectangle(Rect x,Rect y){return x.left==y.left&&x.top==y.top&&x.right==y.right&&x.bottom==y.bottom;}
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"indicator rectangle event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||!Rectangle(x.rect,y.rect)||!Rectangle(x.character,y.character)||!Rectangle(x.line,y.line)){std::fprintf(stderr,"indicator rectangle event %zu op%d/%d args%td/%td\n",i,x.operation,y.operation,x.first,y.first);return false;}}return true;}
bool Policies(){for(bool bidi:{false,true})for(int start:{0,4,9})for(int end:{10,16})for(int second:{-1,0,6})for(int x:{-20,0,15})for(int sub:{0,1})for(int indicator:{0,3})for(int state:{0,1}){PortIndicatorRect::Scene a;OriginalIndicatorRect::Scene b;PortIndicatorRect::DrawIndicator(indicator,start,end,&a.surface,a.style,&a.line,x,PortIndicatorRect::PRectangle(0,1.25,100,20.75),second,sub,static_cast<PortIndicatorRect::Indicator::State>(state),7,bidi,2);OriginalIndicatorRect::DrawIndicator(indicator,start,end,&b.surface,b.style,&b.line,x,OriginalIndicatorRect::PRectangle(0,1.25,100,20.75),second,sub,static_cast<OriginalIndicatorRect::Indicator::State>(state),7,bidi,2);if(!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.style.maxAscent=14.75;s.style.maxDescent=5.75;s.line.scale=6.25;s.trace.onDraw=nullptr;}
template<typename Scene>void Drop(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.style.maxAscent=17.25;s.style.maxDescent=7.25;s.trace.onDrop=nullptr;}
bool ReentrantFailures(){for(bool bidi:{false,true})for(int fail=-1;fail<30;++fail){PortIndicatorRect::Scene a;OriginalIndicatorRect::Scene b;a.trace.onDraw=Change<PortIndicatorRect::Scene>;b.trace.onDraw=Change<OriginalIndicatorRect::Scene>;a.trace.onDrop=Drop<PortIndicatorRect::Scene>;b.trace.onDrop=Drop<OriginalIndicatorRect::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortIndicatorRect::DrawIndicator(3,4,16,&a.surface,a.style,&a.line,5,PortIndicatorRect::PRectangle(0,1.25,100,20.75),6,1,PortIndicatorRect::Indicator::State::normal,7,bidi,2);}catch(const std::runtime_error&){ae=true;}try{OriginalIndicatorRect::DrawIndicator(3,4,16,&b.surface,b.style,&b.line,5,OriginalIndicatorRect::PRectangle(0,1.25,100,20.75),6,1,OriginalIndicatorRect::Indicator::State::normal,7,bidi,2);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_indicator_rect_reference(){if(!Policies()||!ReentrantFailures())return false;std::puts("PASS original EditView indicator/bidi rectangles, first-character metrics and object lifetimes with reentrant exceptions");return true;}
