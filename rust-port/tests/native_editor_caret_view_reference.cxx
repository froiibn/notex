#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortCaretView{
#include "editor_caret_view_fixture.inc"
#include "notex_editor_caret_view_ffi.h"
#include "notex_editor_caret_view_methods.inc"
}
namespace OriginalCaretView{
#include "editor_caret_view_fixture.inc"
#include "notex_reference_editor_caret_view.inc"
}
namespace{
struct Result{ptrdiff_t position=0,space=0;bool operator==(const Result&o)const{return position==o.position&&space==o.space;}};
template<typename E>void Configure(E&e,int flags){e.hasFocus=flags&1;e.caret.active=flags&2;e.caret.on=flags&4;e.caret.period=flags&8?0:500;e.horizontalScrollBarVisible=flags&16;e.virtualSpace=flags&32;e.vs.annotationVisible=flags&64?Scintilla::AnnotationVisible::Standard:Scintilla::AnnotationVisible::Hidden;e.wrapChanged=flags&128;e.marginView.highlightDelimiter.enabled=flags&256;e.desiredX=flags&512?e.xOffset:e.xOffset+17;if(flags&1024)e.posDrag=typename E::SelectionPositionType(62,2);e.sel.RangeMain().caret=typename E::SelectionPositionType(flags%2?43:49,1);e.hitPosition=flags&4?120:flags&2?100:45;}
template<typename E>Result Run(E&e,int kind,int argument){Result result;switch(kind){case 0:e.MoveCaretInsideView(argument%2);break;case 1:e.SetXYScroll(typename E::XYScrollPosition(argument*25,argument*3));break;case 2:e.ScrollRange(typename E::SelectionRangeType(typename E::SelectionPositionType(23)));break;case 3:e.EnsureCaretVisible(argument&1,argument&2,argument&4);break;case 4:e.ShowCaretAtCurrentPosition();break;case 5:e.DropCaret();break;case 6:e.CaretSetPeriod(argument?argument*100:0);break;case 7:e.InvalidateCaret();break;case 8:e.MovedCaret(typename E::SelectionPositionType(43),typename E::SelectionPositionType(argument%2?-1:19),argument&2,typename E::PolicyType{});break;case 9:{const auto pos=e.PositionUpOrDown(typename E::SelectionPositionType(argument%2?49:43,1),argument%3-1,argument%2?-1:17);result.position=pos.Position();result.space=pos.VirtualSpace();break;}}return result;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"caret view events%zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||!(x.rect==y.rect)||x.x!=y.x||x.y!=y.y){std::fprintf(stderr,"caret view event%zu op%d/%d %td/%td,%td/%td point%g/%g,%g/%g\n",i,x.op,y.op,x.a,y.a,x.b,y.b,x.x,y.x,x.y,y.y);return false;}}if(a.caret.active!=b.caret.active||a.caret.on!=b.caret.on||a.caret.period!=b.caret.period||a.topLine!=b.topLine||a.xOffset!=b.xOffset||a.scrollWidth!=b.scrollWidth||a.sel.Count()!=b.sel.Count())return false;for(size_t i=0;i<a.sel.Count();++i)if(a.sel.Range(i).caret.Position()!=b.sel.Range(i).caret.Position()||a.sel.Range(i).caret.VirtualSpace()!=b.sel.Range(i).caret.VirtualSpace())return false;return true;}
template<typename E>void Mutate(E*e){e->xOffset=11;e->topLine=4;e->vs.lineHeight=7;e->caret.period=200;e->hasFocus=false;e->vs.annotationVisible=Scintilla::AnnotationVisible::Standard;e->sel.ranges.emplace_back(typename E::SelectionPositionType(91));e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<10;++kind)for(int flags=0;flags<2048;flags+=3)for(int argument=0;argument<8;++argument){PortCaretView::Editor a;OriginalCaretView::Editor b;Configure(a,flags);Configure(b,flags);if(!(Run(a,kind,argument)==Run(b,kind,argument))||!Same(a,b)){std::fprintf(stderr,"caret view policy%d/%d/%d\n",kind,flags,argument);return false;}}return true;}
bool Failures(){for(int kind=0;kind<10;++kind)for(int fail=-1;fail<150;++fail)for(bool mutate:{false,true}){PortCaretView::Editor a;OriginalCaretView::Editor b;Configure(a,1515);Configure(b,1515);a.trace.fail=b.trace.fail=fail;if(mutate){a.trace.mutate=Mutate<PortCaretView::Editor>;b.trace.mutate=Mutate<OriginalCaretView::Editor>;}bool at=false,bt=false;Result x,y;try{x=Run(a,kind,5);}catch(const std::runtime_error&){at=true;}try{y=Run(b,kind,5);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&!(x==y))||!Same(a,b)){std::fprintf(stderr,"caret view failure%d/%d/%d\n",kind,fail,mutate);return false;}}return true;}
bool MutationTimes(){for(int kind=0;kind<10;++kind)for(int when=0;when<130;++when){PortCaretView::Editor a;OriginalCaretView::Editor b;Configure(a,1515);Configure(b,1515);a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutate<PortCaretView::Editor>;b.trace.mutate=Mutate<OriginalCaretView::Editor>;if(!(Run(a,kind,5)==Run(b,kind,5))||!Same(a,b)){std::fprintf(stderr,"caret view mutation%d/%d\n",kind,when);return false;}}return true;}
}
extern "C" bool notex_compare_editor_caret_view_reference(){if(!Policies()||!Failures()||!MutationTimes())return false;std::puts("PASS original Editor caret visibility/scroll application/blink/invalidation/MovedCaret/up-down annotations plus dynamic selection/reentrant failures");return true;}
