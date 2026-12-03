#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <limits>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Geometry.h"
#include "Position.h"
namespace PortPaint{
#include "editor_paint_fixture.inc"
#include "notex_editor_paint_ffi.h"
#include "notex_editor_paint_methods.inc"
}
namespace OriginalPaint{
#include "editor_paint_fixture.inc"
#include "notex_reference_editor_paint.inc"
}
namespace{
template<typename E>void Configure(E&e,int flags,int paint){e.view.bufferedDraw=flags&1;e.vs.marginInside=flags&2;e.notifyUpdate=flags&4;e.wrapChanged=flags&8;e.paintingAllText=flags&16;e.marginView.pixmapSelPattern->initialised=flags&32;e.horizontalScrollBarVisible=flags&64;e.trackLineWidth=flags&128;e.fineRunning=flags&256;e.wrapping=flags&512;e.paintState=static_cast<typename E::PaintState>(paint);e.vs.fixedColumnWidth=flags&1024?0:22;e.drawingAvailable=flags&4;e.measureAvailable=flags&8;e.modified=flags&16;e.insideWrapScroll=flags&32;e.topLine=flags&64?30:3;e.trace.events.clear();}
template<typename E>ptrdiff_t Run(E&e,int kind){using namespace Scintilla;using namespace Scintilla::Internal;PRectangle area(0,0,200,160);switch(kind){case 0:e.externalArea=&area;e.PaintSelMargin(&e.main,area);e.externalArea=nullptr;break;case 1:e.RefreshPixMaps(&e.main);break;case 2:e.Paint(&e.main,area);break;case 3:{RangeToFormat old{reinterpret_cast<void*>(10),reinterpret_cast<void*>(11),{1,2,100,200},{},{3,19}};e.legacyFormat=&old;const auto result=e.FormatRange(Message::FormatRange,1,reinterpret_cast<sptr_t>(&old));e.legacyFormat=nullptr;return result;}case 4:return e.TextWidth(1,"sample");case 5:e.SetVerticalScrollPos();break;case 6:e.ChangeScrollBars();break;case 7:e.ChangeSize();break;case 8:{RangeToFormatFull full{reinterpret_cast<void*>(10),reinterpret_cast<void*>(11),{1,2,100,200},{},{ptrdiff_t(1)<<40,(ptrdiff_t(1)<<40)+19}};e.fullFormat=&full;const auto result=e.FormatRange(Message::FormatRangeFull,0,reinterpret_cast<sptr_t>(&full));e.fullFormat=nullptr;return result;}}return 0;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"paint events %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.id!=y.id||x.a!=y.a||x.b!=y.b||!(x.rect==y.rect)||(!(std::isnan(x.real)&&std::isnan(y.real))&&x.real!=y.real)){std::fprintf(stderr,"paint event%zu op%d/%d id%d/%d %td/%td,%td/%td\n",i,x.op,y.op,x.id,y.id,x.a,y.a,x.b,y.b);return false;}}return a.redrawPendingText==b.redrawPendingText&&a.redrawPendingMargin==b.redrawPendingMargin&&a.paintAbandonedByStyling==b.paintAbandonedByStyling&&a.scrollWidth==b.scrollWidth&&a.topLine==b.topLine&&a.insideWrapScroll==b.insideWrapScroll&&a.scrollToAfterWrap==b.scrollToAfterWrap&&static_cast<int>(a.paintState)==static_cast<int>(b.paintState);}
template<typename E>void Mutate(E*e){e->vs.rightMarginWidth=11;e->vs.leftMarginWidth=9;e->vs.fixedColumnWidth=31;e->vs.lineHeight=17;e->vs.styles[32].back=Scintilla::Internal::ColourRGBA(0xff654321);if(e->externalArea){e->externalArea->top=7;e->externalArea->bottom=95;}if(e->legacyFormat){e->legacyFormat->chrg={8,32};e->legacyFormat->hdcTarget=reinterpret_cast<void*>(12);}if(e->fullFormat){e->fullFormat->chrg={8,32};e->fullFormat->hdcTarget=reinterpret_cast<void*>(12);}e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<9;++kind)for(int flags=0;flags<2048;++flags)for(int paint=0;paint<3;++paint){PortPaint::Editor a;OriginalPaint::Editor b;Configure(a,flags,paint);Configure(b,flags,paint);const auto x=Run(a,kind),y=Run(b,kind);if(x!=y||!Same(a,b)){std::fprintf(stderr,"paint case%d/%d/%d\n",kind,flags,paint);return false;}}return true;}
bool Failures(){for(int kind=0;kind<9;++kind)for(int failure=-1;failure<65;++failure)for(bool change:{false,true}){PortPaint::Editor a;OriginalPaint::Editor b;Configure(a,255,1);Configure(b,255,1);a.wrapChanged=b.wrapChanged=false;a.trace.fail=b.trace.fail=failure;if(change){a.trace.mutate=Mutate<PortPaint::Editor>;b.trace.mutate=Mutate<OriginalPaint::Editor>;}bool at=false,bt=false;ptrdiff_t x=0,y=0;try{x=Run(a,kind);}catch(const std::runtime_error&){at=true;}try{y=Run(b,kind);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&x!=y)||!Same(a,b)){std::fprintf(stderr,"paint failcase%d/%d/%d\n",kind,failure,change);return false;}}return true;}
bool MutationTimes(){for(int kind:{0,1,2,3,6,7,8})for(int when=0;when<50;++when){PortPaint::Editor a;OriginalPaint::Editor b;Configure(a,255,1);Configure(b,255,1);a.wrapChanged=b.wrapChanged=false;a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutate<PortPaint::Editor>;b.trace.mutate=Mutate<OriginalPaint::Editor>;if(Run(a,kind)!=Run(b,kind)||!Same(a,b)){std::fprintf(stderr,"paint mutatecase%d/%d\n",kind,when);return false;}}return true;}
template<typename E>void MutateScroll(E*e){e->topLine=30;e->maximum=14;e->trace.mutate=nullptr;}
template<typename E>void MutatePaint(E*e){e->paintState=E::PaintState::abandoned;e->paintAbandonedByStyling=true;e->view.bufferedDraw=!e->view.bufferedDraw;e->trace.mutate=nullptr;}
bool StageMutations(){for(int kind:{2,6})for(int when=0;when<50;++when){PortPaint::Editor a;OriginalPaint::Editor b;Configure(a,255,1);Configure(b,255,1);a.wrapChanged=b.wrapChanged=false;a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=kind==2?MutatePaint<PortPaint::Editor>:MutateScroll<PortPaint::Editor>;b.trace.mutate=kind==2?MutatePaint<OriginalPaint::Editor>:MutateScroll<OriginalPaint::Editor>;if(Run(a,kind)!=Run(b,kind)||!Same(a,b)){std::fprintf(stderr,"paint stagemutate%d/%d\n",kind,when);return false;}}return true;}
bool MissingPixmaps(){for(bool buffered:{false,true})for(int mask=0;mask<4;++mask){PortPaint::Editor a;OriginalPaint::Editor b;a.view.bufferedDraw=b.view.bufferedDraw=buffered;if(mask&1){a.view.pixmapLine.reset();b.view.pixmapLine.reset();}if(mask&2){a.marginView.pixmapSelMargin.reset();b.marginView.pixmapSelMargin.reset();}a.trace.events.clear();b.trace.events.clear();a.RefreshPixMaps(&a.main);b.RefreshPixMaps(&b.main);if(!Same(a,b))return false;}return true;}
bool WidthAndPrintNull(){for(double width:{-2147483649.0,-2.5,-1.5,-0.5,0.0,0.5,1.5,2.5,2147483648.0,std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()}){PortPaint::Editor a;OriginalPaint::Editor b;a.textWidth=b.textWidth=width;a.trace.events.clear();b.trace.events.clear();const auto first=a.TextWidth(3,"width"),last=b.TextWidth(3,"width");if(first!=last||!Same(a,b)){std::fprintf(stderr,"width %.17g result%ld/%ld\n",width,first,last);return false;}}PortPaint::Editor a;OriginalPaint::Editor b;a.trace.events.clear();b.trace.events.clear();return a.FormatRange(Scintilla::Message::FormatRange,1,0)==b.FormatRange(Scintilla::Message::FormatRange,1,0)&&Same(a,b);}
}
extern "C" bool notex_compare_editor_paint_reference(){if(!Policies()||!Failures()||!MutationTimes()||!StageMutations()||!MissingPixmaps()||!WidthAndPrintNull())return false;std::puts("PASS original Editor paint/margin/pixmap/printing/text metrics/scrollbars/size policies, borrowed rectangles, surface lifetime and reentrant failures");return true;}


