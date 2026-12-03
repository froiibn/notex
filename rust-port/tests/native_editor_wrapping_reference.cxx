#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <future>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <thread>
#include <tuple>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortWrapping{
#include "editor_wrapping_fixture.inc"
#include "notex_editor_wrapping_ffi.h"
#include "notex_editor_wrapping_methods.inc"
}
namespace OriginalWrapping{
#include "editor_wrapping_fixture.inc"
#include "notex_reference_editor_wrapping.inc"
}
namespace{
template<typename E>void Configure(E&e,int flags,int pending){e.vs.wrap.state=flags&1?Scintilla::Wrap::Word:Scintilla::Wrap::None;e.vs.annotationVisible=static_cast<Scintilla::AnnotationVisible>((flags>>1)%4);e.idleAvailable=flags&8;e.surfaceAvailable=flags&16;e.wrapWidth=flags&32?100:0x7ffffff;e.wrapPending.start=pending;e.wrapPending.end=flags&64?4:10;e.view.llc.level=static_cast<Scintilla::LineCache>((flags>>3)%4);if(flags&128)e.scrollToAfterWrap=typename E::LineDocSub{2,1};}
template<typename E>bool Run(E&e,int kind,int argument){using Surface=decltype(typename std::remove_reference_t<decltype(e.view)>{});(void)sizeof(Surface);if(kind==0)return e.Wrapping();if(kind==1){e.NeedWrapping(argument,argument+4);return false;}if(kind==2){e.view.nullLayout=argument%2==0;typename std::conditional_t<std::is_same_v<E,PortWrapping::Editor>,PortWrapping::Surface,OriginalWrapping::Surface>surface{&e.trace};return e.WrapOneLine(&surface,argument);}if(kind==3){typename std::conditional_t<std::is_same_v<E,PortWrapping::Editor>,PortWrapping::Surface,OriginalWrapping::Surface>surface{&e.trace};return e.WrapBlock(&surface,argument,argument+6);}return e.WrapLines(static_cast<typename E::WrapScope>(argument));}
template<typename A,typename B>bool Same(A&a,B&b,bool ordered=true){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"wrap eventcount %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}if(ordered){for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||x.real!=y.real){std::fprintf(stderr,"wrap event%zu op%d/%d args%td/%td,%td/%td real%g/%g\n",i,x.op,y.op,x.a,y.a,x.b,y.b,x.real,y.real);return false;}}}else{for(auto&event:a.trace.events)if(event.op==2&&event.real==200)event.a=0;for(auto&event:b.trace.events)if(event.op==2&&event.real==200)event.a=0;const auto compare=[](const auto&x,const auto&y){return std::tie(x.op,x.a,x.b,x.real)<std::tie(y.op,y.a,y.b,y.real);};std::sort(a.trace.events.begin(),a.trace.events.end(),compare);std::sort(b.trace.events.begin(),b.trace.events.end(),compare);for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||x.real!=y.real)return false;}}return a.wrapPending.start==b.wrapPending.start&&a.wrapPending.end==b.wrapPending.end&&a.wrapWidth==b.wrapWidth&&a.topLine==b.topLine&&a.insideWrapScroll==b.insideWrapScroll&&a.contraction.heights==b.contraction.heights&&a.durationWrapOneByte.bytes==b.durationWrapOneByte.bytes&&a.durationWrapOneByte.sampled==b.durationWrapOneByte.sampled;}
template<typename E>void Mutation(E*e){e->vs.annotationVisible=Scintilla::AnnotationVisible::Standard;e->vs.textStart=31;e->vs.rightMarginWidth=12;e->wrapPending.start=2;e->wrapPending.end=8;e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<5;++kind)for(int flags=0;flags<256;++flags)for(int pending:{0,3,11})for(int argument:{0,1,2}){PortWrapping::Editor a;OriginalWrapping::Editor b;Configure(a,flags,pending);Configure(b,flags,pending);PortWrapping::activeTrace=&a.trace;const bool x=Run(a,kind,argument);OriginalWrapping::activeTrace=&b.trace;const bool y=Run(b,kind,argument);if(x!=y||!Same(a,b)){std::fprintf(stderr,"wrap policycase%d/%d/%d/%d\n",kind,flags,pending,argument);return false;}}return true;}
bool Parallel(){for(unsigned threads:{2u,4u,8u})for(int level=0;level<4;++level)for(bool safe:{false,true}){PortWrapping::Editor a;OriginalWrapping::Editor b;a.view.maxLayoutThreads=b.view.maxLayoutThreads=threads;a.view.llc.level=b.view.llc.level=static_cast<Scintilla::LineCache>(level);PortWrapping::Surface x{&a.trace,safe};OriginalWrapping::Surface y{&b.trace,safe};PortWrapping::activeTrace=&a.trace;const bool ar=a.WrapBlock(&x,0,12);OriginalWrapping::activeTrace=&b.trace;const bool br=b.WrapBlock(&y,0,12);if(ar!=br||!Same(a,b,!safe)){std::fprintf(stderr,"wrap parallelcase%u/%d/%d\n",threads,level,safe);return false;}}return true;}
bool ReentryFailures(){for(int kind:{1,2,3,4})for(int failure=-1;failure<140;++failure)for(bool change:{false,true}){PortWrapping::Editor a;OriginalWrapping::Editor b;Configure(a,255,0);Configure(b,255,0);a.trace.fail=b.trace.fail=failure;if(change){a.trace.mutate=Mutation<PortWrapping::Editor>;b.trace.mutate=Mutation<OriginalWrapping::Editor>;}bool at=false,bt=false,ar=false,br=false;PortWrapping::activeTrace=&a.trace;try{ar=Run(a,kind,1);}catch(const std::runtime_error&){at=true;}OriginalWrapping::activeTrace=&b.trace;try{br=Run(b,kind,1);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&ar!=br)||!Same(a,b)){std::fprintf(stderr,"wrap failurecase%d/%d/%d\n",kind,failure,change);return false;}}return true;}
bool MutationTimes(){for(int kind:{3,4})for(int when=0;when<150;++when){PortWrapping::Editor a;OriginalWrapping::Editor b;Configure(a,255,0);Configure(b,255,0);a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutation<PortWrapping::Editor>;b.trace.mutate=Mutation<OriginalWrapping::Editor>;PortWrapping::activeTrace=&a.trace;const bool ar=Run(a,kind,1);OriginalWrapping::activeTrace=&b.trace;const bool br=Run(b,kind,1);if(ar!=br||!Same(a,b)){std::fprintf(stderr,"wrap mutationcase%d/%d\n",kind,when);return false;}}return true;}
}
extern "C" bool notex_compare_editor_wrapping_reference(){if(!Policies()||!Parallel()||!ReentryFailures()||!MutationTimes())return false;std::puts("PASS original Editor complete wrapping scopes/parallel short and long lines/cache/annotations/heights/timing plus reentrant failure lifetimes");return true;}

