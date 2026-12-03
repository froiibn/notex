#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortViewport {
#include "editor_viewport_fixture.inc"
#include "notex_editor_viewport_ffi.h"
#include "notex_editor_viewport_methods.inc"
}
namespace OriginalViewport {
#include "editor_viewport_fixture.inc"
#include "notex_reference_editor_viewport.inc"
}
namespace {
struct Result{ptrdiff_t a=0;double x=0,y=0;Scintilla::Internal::PRectangle rect{};bool operator==(const Result&o)const{return a==o.a&&x==o.x&&y==o.y&&rect==o.rect;}};
template<typename E>Result Run(E&editor,int kind,int argument){Result r;using namespace Scintilla::Internal;switch(kind){
 case 0:editor.InvalidateStyleData();break;case 1:editor.InvalidateStyleRedraw();break;case 2:editor.RefreshStyleData();break;
 case 3:{auto p=editor.DocumentPointFromView(Point(-3.25,4.5));r.x=p.x;r.y=p.y;break;}
 case 4:r.a=editor.TopLineOfMain();break;case 5:{auto p=editor.ClientSize();r.x=p.x;r.y=p.y;break;}
 case 6:r.rect=editor.GetTextRectangle();break;case 7:r.a=editor.LinesOnScreen();break;case 8:r.a=editor.LinesToScroll();break;
 case 9:r.a=editor.MaxScrollPos();break;case 10:editor.SetTopLine(argument);break;case 11:r.a=editor.AbandonPaint();break;
 case 12:editor.RedrawRect(PRectangle(argument-10,-3.5,argument+40,208.5));break;case 13:editor.Redraw();break;
 case 14:editor.RedrawSelMargin(argument,argument%2);break;case 15:r.rect=editor.RectangleFromRange(typename E::RangeType(argument,argument+21),argument%3);break;
 case 16:editor.InvalidateRange(argument,argument+21);break;case 17:{auto p=editor.E::GetVisibleOriginInMain();r.x=p.x;r.y=p.y;break;}
 }return r;}
template<typename E>void Configure(E&e,int flags,int paint,int height){e.wMargin.created=flags&1;e.vs.maskInLine=flags&2;e.vs.maskDrawInText=flags&4;e.redrawPendingText=flags&8;e.redrawPendingMargin=flags&16;e.paintingAllText=flags&32;e.endAtLastLine=flags&64;e.stylesValid=flags&128;e.paintState=static_cast<typename E::PaintState>(paint);e.vs.lineHeight=height;e.view.overlap=flags&4;e.xOffset=flags&1?0:7;e.topLine=flags%7;e.surfaceAvailable=flags&4;e.vs.largestMarkerHeight=flags&2?3:31;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"viewport events %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||!(x.rect==y.rect)){std::fprintf(stderr,"viewport event%zu %d/%d %td/%td\n",i,x.op,y.op,x.a,y.a);return false;}}return a.stylesValid==b.stylesValid&&a.vs.technology==b.vs.technology&&a.topLine==b.topLine&&a.posTopLine==b.posTopLine&&a.redrawPendingText==b.redrawPendingText&&a.redrawPendingMargin==b.redrawPendingMargin&&static_cast<int>(a.paintState)==static_cast<int>(b.paintState);}
template<typename E>void Mutate(E*e){e->vs.textStart=31;e->vs.rightMarginWidth=11;e->vs.largestMarkerHeight=25;e->vs.lineHeight=9;e->vs.maskInLine=1;e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<18;++kind)for(int flags=0;flags<256;++flags)for(int paint=0;paint<3;++paint)for(int argument:{-1,0,3,27}){PortViewport::OffsetEditor a;OriginalViewport::OffsetEditor b;Configure(a,flags,paint,flags%2?13:7);Configure(b,flags,paint,flags%2?13:7);const auto x=Run(a,kind,argument),y=Run(b,kind,argument);if(!(x==y)||!Same(a,b)){std::fprintf(stderr,"viewport case %d/%d/%d/%d\n",kind,flags,paint,argument);return false;}}return true;}
bool ReentryFailures(){for(int kind=0;kind<18;++kind)for(int failure=-1;failure<36;++failure)for(bool change:{false,true}){if(kind==0||kind==4||kind==11||kind==17)continue;PortViewport::Editor a;OriginalViewport::Editor b;Configure(a,0,0,13);Configure(b,0,0,13);a.trace.fail=b.trace.fail=failure;if(change){a.trace.mutate=Mutate<PortViewport::Editor>;b.trace.mutate=Mutate<OriginalViewport::Editor>;}bool at=false,bt=false;Result x,y;try{x=Run(a,kind,3);}catch(const std::runtime_error&){at=true;}try{y=Run(b,kind,3);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&!(x==y))||!Same(a,b)){std::fprintf(stderr,"viewport failure case %d/%d/%d\n",kind,failure,change);return false;}}return true;}
}
extern "C" bool notex_compare_editor_viewport_reference(){if(!Policies()||!ReentryFailures())return false;std::puts("PASS original Editor styling, surface lifetimes, viewport transforms, repaint clipping/margins, range geometry and reentrant failure order");return true;}
