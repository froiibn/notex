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
#include "Debugging.h"
namespace PortEditViewPaint{
#include "edit_view_paint_fixture.inc"
#include "../engine/scintilla_edit_view_paint_native.inc"
#include "../engine/scintilla_edit_view_paint_methods.inc"
}
namespace OriginalEditViewPaint{
#include "edit_view_paint_fixture.inc"
#include "notex_reference_edit_view_paint.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"paint event count %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.third!=y.third||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"paint event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return a.view.lineWidthMaxSeen==b.view.lineWidthMaxSeen;}
template<typename Scene>void Set(Scene&s,int flags,int phases){s.view.bufferedDraw=flags&1;s.style.marginInside=flags&2;s.style.leftMarginWidth=flags&4?2:0;s.model.xOffset=flags&8?2:0;s.style.selection.visible=flags&16;s.style.braceHighlightIndicatorSet=flags&32;s.style.caretLine.subLine=flags&64;s.model.bidi=flags&128;s.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phases);s.view.missing=flags&32;}
bool Policies(){for(int flags=0;flags<256;++flags)for(int phases=0;phases<3;++phases)for(double top:{0.,13.25})for(double bottom:{25.,90.})for(int edge:{0,1,3}){PortEditViewPaint::Scene a;OriginalEditViewPaint::Scene b;Set(a,flags,phases);Set(b,flags,phases);a.style.edgeState=b.style.edgeState=static_cast<Scintilla::EdgeVisualStyle>(edge);a.view.PaintText(&a.window,a.model,a.style,PortEditViewPaint::PRectangle(0,top,100,bottom),PortEditViewPaint::PRectangle(0,0,120,100));b.view.PaintText(&b.window,b.model,b.style,OriginalEditViewPaint::PRectangle(0,top,100,bottom),OriginalEditViewPaint::PRectangle(0,0,120,100));if(!Same(a,b)){std::fprintf(stderr,"paint case %d/%d/%f/%f/%d\n",flags,phases,top,bottom,edge);return false;}}return true;}
bool EmptySingleLineAndEarlyClip(){for(int count:{0,1,2})for(int drag:{-1,20})for(double right:{3.,100.}){PortEditViewPaint::Scene a;OriginalEditViewPaint::Scene b;Set(a,254,2);Set(b,254,2);a.contraction.count=b.contraction.count=count;a.model.posDrag.position=b.model.posDrag.position=drag;a.model.bracesMatchStyle=b.model.bracesMatchStyle=35;a.style.braceBadLightIndicatorSet=b.style.braceBadLightIndicatorSet=true;a.view.PaintText(&a.window,a.model,a.style,PortEditViewPaint::PRectangle(0,0,right,90),PortEditViewPaint::PRectangle(0,0,120,100));b.view.PaintText(&b.window,b.model,b.style,OriginalEditViewPaint::PRectangle(0,0,right,90),OriginalEditViewPaint::PRectangle(0,0,120,100));if(!Same(a,b))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.view.bufferedDraw=true;s.style.lineHeight=9;s.model.top=1;s.style.selection.visible=false;s.trace.onDraw=nullptr;}
template<typename Scene>void Drop(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.style.theMultiEdge.push_back({20,Scintilla::Internal::ColourRGBA(42)});s.style.rightMarginWidth=7;s.trace.onDrop=nullptr;}
bool ReentrantFailures(){for(bool change:{false,true})for(int fail=-1;fail<160;++fail){PortEditViewPaint::Scene a;OriginalEditViewPaint::Scene b;Set(a,254,2);Set(b,254,2);a.style.edgeState=b.style.edgeState=Scintilla::EdgeVisualStyle::MultiLine;if(change){a.trace.onDraw=Change<PortEditViewPaint::Scene>;b.trace.onDraw=Change<OriginalEditViewPaint::Scene>;a.trace.onDrop=Drop<PortEditViewPaint::Scene>;b.trace.onDrop=Drop<OriginalEditViewPaint::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.PaintText(&a.window,a.model,a.style,PortEditViewPaint::PRectangle(0,0,100,90),PortEditViewPaint::PRectangle(0,0,120,100));}catch(const std::runtime_error&){ae=true;}try{b.view.PaintText(&b.window,b.model,b.style,OriginalEditViewPaint::PRectangle(0,0,100,90),OriginalEditViewPaint::PRectangle(0,0,120,100));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_paint_reference(){if(!Policies()||!EmptySingleLineAndEarlyClip()||!ReentrantFailures())return false;std::puts("PASS original EditView PaintText phases/cache/braces/buffering/beyond-EOF, lifetimes and reentrant failures");return true;}
