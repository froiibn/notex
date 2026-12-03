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
namespace PortLine{
#include "edit_view_line_fixture.inc"
#include "../engine/scintilla_edit_view_line_native.inc"
#include "../engine/scintilla_edit_view_line_methods.inc"
}
namespace OriginalLine{
#include "edit_view_line_fixture.inc"
#include "notex_reference_edit_view_line.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"drawline event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto &x=a.events[i];const auto &y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.third!=y.third||x.real!=y.real){std::fprintf(stderr,"drawline event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int flags,int phases){s.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phases);s.view.bufferedDraw=flags&1;s.view.overlap=flags&2;s.style.selection.visible=flags&4;s.style.opaque=flags&8;s.line.wrapIndent=flags&16?0.:5.75;}
bool Policies(){for(int phase=0;phase<512;++phase)for(int phases=0;phases<3;++phases)for(int flags=0;flags<32;++flags)for(int sub:{0,1,3}){PortLine::Scene a;OriginalLine::Scene b;Set(a,flags,phases);Set(b,flags,phases);a.view.DrawLine(&a.surface,a.model,a.style,&a.line,2,7,15,PortLine::PRectangle(0,1,50,30),sub,static_cast<PortLine::DrawPhase>(phase));b.view.DrawLine(&b.surface,b.model,b.style,&b.line,2,7,15,OriginalLine::PRectangle(0,1,50,30),sub,static_cast<OriginalLine::DrawPhase>(phase));if(!Same(a.trace,b.trace)){std::fprintf(stderr,"drawline case %d/%d/%d/%d\n",phase,phases,flags,sub);return false;}}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.view.phasesDraw=Scintilla::PhasesDraw::One;s.style.selection.visible=false;s.line.wrapIndent=0;s.style.opaque=false;s.trace.onDraw=nullptr;}
bool MutationsAndFailures(){for(int sub:{0,1})for(int fail=-1;fail<45;++fail){PortLine::Scene a;OriginalLine::Scene b;Set(a,12,1);Set(b,12,1);a.trace.onDraw=Change<PortLine::Scene>;b.trace.onDraw=Change<OriginalLine::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.DrawLine(&a.surface,a.model,a.style,&a.line,2,7,15,PortLine::PRectangle(0,1,50,30),sub,static_cast<PortLine::DrawPhase>(511));}catch(const std::runtime_error&){ae=true;}try{b.view.DrawLine(&b.surface,b.model,b.style,&b.line,2,7,15,OriginalLine::PRectangle(0,1,50,30),sub,static_cast<OriginalLine::DrawPhase>(511));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_line_reference(){if(!Policies()||!MutationsAndFailures())return false;std::puts("PASS original EditView DrawLine complete phase/clipping orchestration, rendering order, reentrant mutations and exceptions");return true;}
