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
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortStyling{
#include "editor_styling_fixture.inc"
#include "notex_editor_styling_ffi.h"
#include "notex_editor_styling_methods.inc"
extern "C" bool notex_editor_header_predicate(unsigned,int)noexcept;
extern "C" size_t notex_editor_view_length(const unsigned char*,size_t)noexcept;
struct Header{
 IdleStyling idleStyling=IdleStyling::None;VirtualSpace virtualSpaceOptions=VirtualSpace::None;
 static char*CharPtrFromSPtr(sptr_t value){return reinterpret_cast<char*>(value);}static constexpr sptr_t SPtrFromUPtr(uptr_t value){return static_cast<sptr_t>(value);}
#include "notex_editor_styling_header_adapter.inc"
};
constexpr Header constexprHeader{};
static_assert(constexprHeader.SynchronousStylingToVisible());
}
namespace OriginalStyling{
#include "editor_styling_fixture.inc"
#include "notex_reference_editor_styling.inc"
struct Header{
 IdleStyling idleStyling=IdleStyling::None;VirtualSpace virtualSpaceOptions=VirtualSpace::None;
 static char*CharPtrFromSPtr(sptr_t value){return reinterpret_cast<char*>(value);}static constexpr sptr_t SPtrFromUPtr(uptr_t value){return static_cast<sptr_t>(value);}
#include "notex_reference_editor_styling_header.inc"
};
}
namespace{
template<typename E>void Configure(E&e,int flags){e.needIdleStyling=flags&1;e.caret.on=flags&2;e.caret.active=flags&4;e.capture=flags&8;e.wrapping=flags&16;e.hasFocus=flags&32;e.paintingAllText=flags&64;e.surfaceAvailable=flags&128;e.view.nullLayout=flags&256;e.marginWindow=flags&512;e.document.styleChanges=flags&1024;e.idleStyling=static_cast<Scintilla::IdleStyling>((flags>>2)%4);e.vs.annotationVisible=static_cast<Scintilla::AnnotationVisible>((flags>>4)%4);e.workNeeded.items=static_cast<decltype(e.workNeeded.items)>(flags%4);e.workNeeded.upTo=25;e.paintState=static_cast<typename E::PaintState>((flags>>7)%3);e.ptMouseLast.y=flags&2?-1:6;e.wrapPending.needed=flags&4;}
template<typename E>ptrdiff_t Run(E&e,int kind,int argument){using namespace Scintilla;using namespace Scintilla::Internal;PRectangle rect(0,1,180,45);switch(kind){case 0:return e.Idle();case 1:e.TickFor(static_cast<typename E::TickReason>(argument));break;case 2:e.SetFocusState(argument%2);break;case 3:return e.PositionAfterArea(rect);case 4:e.StyleToPositionInView(5+argument*10);break;case 5:return e.PositionAfterMaxStyling(100+argument*10,argument%2);case 6:e.StartIdleStyling(argument%2);break;case 7:e.StyleAreaBounded(rect,argument%2);break;case 8:e.IdleStyle();break;case 9:e.IdleWork();break;case 10:return e.PaintContains(rect);case 11:return e.PaintContainsMargin();case 12:e.CheckForChangeOutsidePaint(typename E::RangeType(argument*10,argument*10+50));break;case 13:e.SetBraceHighlight(argument*10,argument*10+20,argument);break;case 14:e.SetAnnotationHeights(0,6);break;case 15:e.SetAnnotationVisible(static_cast<AnnotationVisible>(argument));break;case 16:e.SetEOLAnnotationVisible(static_cast<EOLAnnotationVisible>(argument));break;}return 0;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"styling events%zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||!(x.rect==y.rect)||x.real!=y.real){std::fprintf(stderr,"styling event%zu op%d/%d %td/%td,%td/%td\n",i,x.op,y.op,x.a,y.a,x.b,y.b);return false;}}return a.needIdleStyling==b.needIdleStyling&&a.hasFocus==b.hasFocus&&a.caret.on==b.caret.on&&a.dwelling==b.dwelling&&a.paintAbandonedByStyling==b.paintAbandonedByStyling&&a.document.endStyled==b.document.endStyled&&a.document.salt==b.document.salt&&a.braces==b.braces&&a.bracesMatchStyle==b.bracesMatchStyle&&a.contraction.heights==b.contraction.heights&&a.vs.annotationVisible==b.vs.annotationVisible&&a.vs.eolAnnotationVisible==b.vs.eolAnnotationVisible&&a.workNeeded.upTo==b.workNeeded.upTo&&static_cast<int>(a.workNeeded.items)==static_cast<int>(b.workNeeded.items);}
template<typename E>void Mutate(E*e){e->vs.lineHeight=7;e->vs.textStart=31;e->idleStyling=Scintilla::IdleStyling::All;e->document.styleChanges=true;e->vs.annotationVisible=Scintilla::AnnotationVisible::Indented;e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<17;++kind)for(int flags=0;flags<2048;flags+=3)for(int argument:{0,1,2,3}){PortStyling::Editor a;OriginalStyling::Editor b;Configure(a,flags);Configure(b,flags);if(Run(a,kind,argument)!=Run(b,kind,argument)||!Same(a,b)){std::fprintf(stderr,"styling policy%d/%d/%d\n",kind,flags,argument);return false;}}return true;}
bool Failures(){for(int kind=0;kind<17;++kind)for(int failure=-1;failure<100;++failure)for(bool mutate:{false,true}){PortStyling::Editor a;OriginalStyling::Editor b;Configure(a,2047);Configure(b,2047);a.trace.fail=b.trace.fail=failure;if(mutate){a.trace.mutate=Mutate<PortStyling::Editor>;b.trace.mutate=Mutate<OriginalStyling::Editor>;}bool at=false,bt=false;ptrdiff_t x=0,y=0;try{x=Run(a,kind,1);}catch(const std::runtime_error&){at=true;}try{y=Run(b,kind,1);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&x!=y)||!Same(a,b)){std::fprintf(stderr,"styling fail%d/%d/%d\n",kind,failure,mutate);return false;}}return true;}
bool HeaderPolicies(){PortStyling::Header a;OriginalStyling::Header b;for(int flags=0;flags<256;++flags){a.idleStyling=b.idleStyling=static_cast<Scintilla::IdleStyling>(flags);a.virtualSpaceOptions=b.virtualSpaceOptions=static_cast<Scintilla::VirtualSpace>(flags);if(a.UserVirtualSpace()!=b.UserVirtualSpace()||a.SynchronousStylingToVisible()!=b.SynchronousStylingToVisible()||a.SetIdle(true)!=b.SetIdle(true))return false;}char text[]="abc\0def";for(size_t length:{size_t(0),size_t(1),size_t(7),size_t(-1)}){const auto x=a.ViewFromParams(reinterpret_cast<intptr_t>(text),length),y=b.ViewFromParams(reinterpret_cast<intptr_t>(text),length);if(x.data()!=y.data()||x.size()!=y.size())return false;}return true;}
bool MutationTimes(){for(int kind:{4,5,7,8,13,14,15})for(int when=0;when<100;++when){PortStyling::Editor a;OriginalStyling::Editor b;Configure(a,2047);Configure(b,2047);a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutate<PortStyling::Editor>;b.trace.mutate=Mutate<OriginalStyling::Editor>;if(Run(a,kind,1)!=Run(b,kind,1)||!Same(a,b)){std::fprintf(stderr,"styling mutation%d/%d\n",kind,when);return false;}}return true;}
}
extern "C" bool notex_compare_editor_styling_reference(){if(!Policies()||!Failures()||!HeaderPolicies()||!MutationTimes())return false;std::puts("PASS original Editor idle/tick/focus, bounded styling, paint/brace invalidation, annotation heights/visibility and semantic header helpers");return true;}
