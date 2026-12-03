#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortFoldLines{
#include "edit_view_fold_lines_fixture.inc"
#include "../engine/scintilla_edit_view_fold_lines_native.inc"
#include "../engine/scintilla_edit_view_fold_lines_methods.inc"
}
namespace OriginalFoldLines{
#include "edit_view_fold_lines_fixture.inc"
#include "notex_reference_edit_view_fold_lines.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"foldlines event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"foldlines event %zu op%d/%d arg%td/%td\n",i,x.operation,y.operation,x.first,y.first);return false;}}return true;}
bool Policies(){for(int level:{0x400,0x2400,0x2401})for(int next:{0x400,0x401,0x402})for(int flags=0;flags<32;++flags)for(int sub:{0,1,2})for(int state=0;state<32;++state){PortFoldLines::Scene a;OriginalFoldLines::Scene b;a.document.level=b.document.level=static_cast<Scintilla::FoldLevel>(level);a.document.next=b.document.next=static_cast<Scintilla::FoldLevel>(next);a.model.foldFlags=b.model.foldFlags=static_cast<Scintilla::FoldFlag>(flags);a.contraction.expanded=b.contraction.expanded=state&1;a.contraction.visible=b.contraction.visible=state&2;a.contraction.nextVisible=b.contraction.nextVisible=state&4;if(state&8){a.style.fold.reset();b.style.fold.reset();}if(state&16){a.style.hidden.reset();b.style.hidden.reset();}PortFoldLines::DrawFoldLines(&a.surface,a.model,a.style,&a.line,3,PortFoldLines::PRectangle(0,1.25,100,20.75),sub);OriginalFoldLines::DrawFoldLines(&b.surface,b.model,b.style,&b.line,3,OriginalFoldLines::PRectangle(0,1.25,100,20.75),sub);if(!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Expand(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.line.lines=5;s.trace.onExpand=nullptr;}
template<typename Scene>void Fill(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.model.foldFlags=static_cast<Scintilla::FoldFlag>(30);s.contraction.visible=true;s.contraction.nextVisible=false;s.trace.onFill=nullptr;}
bool ReentrantFailures(){for(int sub:{0,2})for(int fail=-1;fail<15;++fail){PortFoldLines::Scene a;OriginalFoldLines::Scene b;a.trace.onExpand=Expand<PortFoldLines::Scene>;b.trace.onExpand=Expand<OriginalFoldLines::Scene>;a.trace.onFill=Fill<PortFoldLines::Scene>;b.trace.onFill=Fill<OriginalFoldLines::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortFoldLines::DrawFoldLines(&a.surface,a.model,a.style,&a.line,3,PortFoldLines::PRectangle(0,1.25,100,20.75),sub);}catch(const std::runtime_error&){ae=true;}try{OriginalFoldLines::DrawFoldLines(&b.surface,b.model,b.style,&b.line,3,OriginalFoldLines::PRectangle(0,1.25,100,20.75),sub);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_fold_lines_reference(){if(!Policies()||!ReentrantFailures())return false;std::puts("PASS original EditView complete fold/hidden line painting, colour lookup order and reentrant failures");return true;}
