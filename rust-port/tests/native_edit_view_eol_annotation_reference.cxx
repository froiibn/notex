#include <algorithm>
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
namespace PortEolAnnotation{
#include "edit_view_eol_annotation_fixture.inc"
#include "../engine/scintilla_edit_view_eol_annotation_native.inc"
#include "../engine/scintilla_edit_view_eol_annotation_methods.inc"
}
namespace OriginalEolAnnotation{
#include "edit_view_eol_annotation_fixture.inc"
#include "notex_reference_eol_badge_padding.inc"
#include "notex_reference_edit_view_eol_annotation.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"EOL annotation event count %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom||x.text!=y.text){std::fprintf(stderr,"EOL annotation event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return a.view.maxWidth==b.view.maxWidth;}
bool Policies(){for(int mode:{0,1,2,0x100,0x101,0x102,0x110,0x111,0x112,0x120,0x121,0x122})for(int phase=0;phase<8;++phase)for(int phases=0;phases<3;++phases)for(int flags=0;flags<16;++flags)for(int sub:{1,2}){PortEolAnnotation::Scene a;OriginalEolAnnotation::Scene b;a.style.eolAnnotationVisible=b.style.eolAnnotationVisible=static_cast<Scintilla::EOLAnnotationVisible>(mode);a.view.phasesDraw=b.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phases);a.document.hasAnnotation=b.document.hasAnnotation=flags&1;a.model.hasFold=b.model.hasFold=flags&2;a.model.trackLineWidth=b.model.trackLineWidth=flags&4;a.style.eolAnnotationStyleOffset=b.style.eolAnnotationStyleOffset=flags&8?4:65;a.view.DrawEOLAnnotationText(&a.surface,a.model,a.style,&a.line,2,5,PortEolAnnotation::PRectangle(0,1.25,100,20.75),sub,12.25,static_cast<PortEolAnnotation::DrawPhase>(phase));b.view.DrawEOLAnnotationText(&b.surface,b.model,b.style,&b.line,2,5,OriginalEolAnnotation::PRectangle(0,1.25,100,20.75),sub,12.25,static_cast<OriginalEolAnnotation::DrawPhase>(phase));if(!Same(a,b)){std::fprintf(stderr,"EOL annotation case %d/%d/%d/%d/%d\n",mode,phase,phases,flags,sub);return false;}}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.style.eolAnnotationVisible=Scintilla::EOLAnnotationVisible::AngleCircle;s.style.maxAscent=17.5;s.view.phasesDraw=Scintilla::PhasesDraw::One;s.trace.onDraw=nullptr;s.trace.onMeasure=nullptr;}
bool FailuresAndMutation(){for(int mode:{1,2,0x100,0x122})for(bool measure:{false,true})for(int fail=-1;fail<35;++fail){PortEolAnnotation::Scene a;OriginalEolAnnotation::Scene b;a.style.eolAnnotationVisible=b.style.eolAnnotationVisible=static_cast<Scintilla::EOLAnnotationVisible>(mode);a.trace.onDraw=Change<PortEolAnnotation::Scene>;b.trace.onDraw=Change<OriginalEolAnnotation::Scene>;if(measure){a.trace.onDraw=nullptr;b.trace.onDraw=nullptr;a.trace.onMeasure=Change<PortEolAnnotation::Scene>;b.trace.onMeasure=Change<OriginalEolAnnotation::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.DrawEOLAnnotationText(&a.surface,a.model,a.style,&a.line,2,5,PortEolAnnotation::PRectangle(0,1.25,100,20.75),2,12.25,static_cast<PortEolAnnotation::DrawPhase>(511));}catch(const std::runtime_error&){ae=true;}try{b.view.DrawEOLAnnotationText(&b.surface,b.model,b.style,&b.line,2,5,OriginalEolAnnotation::PRectangle(0,1.25,100,20.75),2,12.25,static_cast<OriginalEolAnnotation::DrawPhase>(511));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_eol_annotation_reference(){if(!Policies()||!FailuresAndMutation())return false;std::puts("PASS original EditView EOL annotation all stadium/box modes, text padding and phases, reentrant failures");return true;}

