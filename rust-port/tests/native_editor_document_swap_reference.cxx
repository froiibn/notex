#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
namespace PortDocumentSwap{
#include "editor_document_swap_fixture.inc"
#include "notex_editor_document_swap_ffi.h"
#include "notex_editor_document_swap_methods.inc"
}
namespace OriginalDocumentSwap{
#include "editor_document_swap_fixture.inc"
#include "notex_reference_editor_document_swap.inc"
}
namespace{
template<typename E>void Prepare(E&e,bool external,int total,bool large){if(external){e.requested=new std::remove_pointer_t<decltype(e.pdoc)>(Scintilla::DocumentOption::Default);e.requested->refs=4;e.requested->total=total;e.requested->large=large;}e.trace.events.clear();}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"document swap events%zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.id!=y.id||x.value!=y.value){std::fprintf(stderr,"document swap event%zu op%d/%d id%d/%d value%td/%td\n",i,x.op,y.op,x.id,y.id,x.value,y.value);return false;}}return a.pdoc->id==b.pdoc->id&&a.pdoc->refs==b.pdoc->refs&&a.pdoc->watchers==b.pdoc->watchers&&static_cast<bool>(a.modelState)==static_cast<bool>(b.modelState)&&a.pcs->large==b.pcs->large&&a.sel.empty==b.sel.empty&&a.targetRange.start==b.targetRange.start&&a.targetRange.end==b.targetRange.end&&a.braces==b.braces&&a.hotspot.first==b.hotspot.first&&a.hotspot.last==b.hotspot.last&&a.hoverIndicatorPos==b.hoverIndicatorPos&&a.scrollToAfterWrap==b.scrollToAfterWrap;}
template<typename E>void Mutate(E*e){e->pdoc->total=11;e->pdoc->large=true;e->trace.mutate=nullptr;}
bool Policies(){for(bool external:{false,true})for(bool large:{false,true})for(int total:{1,7,29}){PortDocumentSwap::Editor a;OriginalDocumentSwap::Editor b;PortDocumentSwap::activeTrace=&a.trace;Prepare(a,external,total,large);OriginalDocumentSwap::activeTrace=&b.trace;Prepare(b,external,total,large);PortDocumentSwap::activeTrace=&a.trace;a.SetDocPointer(a.requested);OriginalDocumentSwap::activeTrace=&b.trace;b.SetDocPointer(b.requested);if(!Same(a,b))return false;}return true;}
bool Failures(){for(bool external:{false,true})for(int fail=-1;fail<40;++fail)for(bool mutate:{false,true}){PortDocumentSwap::Editor a;OriginalDocumentSwap::Editor b;PortDocumentSwap::activeTrace=&a.trace;Prepare(a,external,9,true);OriginalDocumentSwap::activeTrace=&b.trace;Prepare(b,external,9,true);a.trace.fail=b.trace.fail=fail;if(mutate){a.trace.mutate=Mutate<PortDocumentSwap::Editor>;b.trace.mutate=Mutate<OriginalDocumentSwap::Editor>;}bool at=false,bt=false;PortDocumentSwap::activeTrace=&a.trace;try{a.SetDocPointer(a.requested);}catch(const std::runtime_error&){at=true;}OriginalDocumentSwap::activeTrace=&b.trace;try{b.SetDocPointer(b.requested);}catch(const std::runtime_error&){bt=true;}if(at!=bt||!Same(a,b)){std::fprintf(stderr,"document swap failure%d/%d/%d\n",external,fail,mutate);return false;}}return true;}
bool MutationTimes(){for(bool external:{false,true})for(int when=0;when<40;++when){PortDocumentSwap::Editor a;OriginalDocumentSwap::Editor b;PortDocumentSwap::activeTrace=&a.trace;Prepare(a,external,9,true);OriginalDocumentSwap::activeTrace=&b.trace;Prepare(b,external,9,true);a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutate<PortDocumentSwap::Editor>;b.trace.mutate=Mutate<OriginalDocumentSwap::Editor>;PortDocumentSwap::activeTrace=&a.trace;a.SetDocPointer(a.requested);OriginalDocumentSwap::activeTrace=&b.trace;b.SetDocPointer(b.requested);if(!Same(a,b))return false;}return true;}
bool Capabilities(){for(int feature=0;feature<32;++feature)for(int fail=-1;fail<5;++fail){PortDocumentSwap::Editor a;OriginalDocumentSwap::Editor b;a.trace.fail=b.trace.fail=fail;bool at=false,bt=false;int x=0,y=0;try{x=a.SupportsFeature(static_cast<Scintilla::Supports>(feature));}catch(const std::runtime_error&){at=true;}try{y=b.SupportsFeature(static_cast<Scintilla::Supports>(feature));}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&x!=y)||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_editor_document_swap_reference(){if(!Policies()||!Failures()||!MutationTimes()||!Capabilities())return false;std::puts("PASS original Editor document swap watcher/refcount/cache/selection/annotation/reset sequence, exceptions and Surface capability lifetime");return true;}
