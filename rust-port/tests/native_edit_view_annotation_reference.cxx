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
namespace PortAnnotation{
#include "edit_view_annotation_fixture.inc"
#include "../engine/scintilla_edit_view_annotation_native.inc"
#include "../engine/scintilla_edit_view_annotation_methods.inc"
}
namespace OriginalAnnotation{
#include "edit_view_annotation_fixture.inc"
#include "notex_reference_edit_view_annotation.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"annotation event count %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom||x.text!=y.text){std::fprintf(stderr,"annotation event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return a.view.maxWidth==b.view.maxWidth;}
bool Folds(){for(int phase=0;phase<64;++phase)for(int phases=0;phases<3;++phases)for(int sub:{0,2,3})for(int flags=0;flags<8;++flags){PortAnnotation::Scene a;OriginalAnnotation::Scene b;a.view.phasesDraw=b.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phases);a.model.hasFold=b.model.hasFold=flags&1;a.model.trackLineWidth=b.model.trackLineWidth=flags&2;a.style.selection.layer=b.style.selection.layer=flags&4?Scintilla::Layer::OverText:Scintilla::Layer::Base;a.view.DrawFoldDisplayText(&a.surface,a.model,a.style,&a.line,2,5,PortAnnotation::PRectangle(0,1.25,100,20.75),sub,12.25,static_cast<PortAnnotation::DrawPhase>(phase));b.view.DrawFoldDisplayText(&b.surface,b.model,b.style,&b.line,2,5,OriginalAnnotation::PRectangle(0,1.25,100,20.75),sub,12.25,static_cast<OriginalAnnotation::DrawPhase>(phase));if(!Same(a,b))return false;}return true;}
bool Annotations(){for(int phase:{0,1,4,5,511})for(int mode=0;mode<4;++mode)for(int sub:{3,4,5})for(int flags=0;flags<16;++flags){PortAnnotation::Scene a;OriginalAnnotation::Scene b;a.style.annotationVisible=b.style.annotationVisible=static_cast<Scintilla::AnnotationVisible>(mode);a.document.hasAnnotation=b.document.hasAnnotation=flags&1;a.model.trackLineWidth=b.model.trackLineWidth=flags&2;a.document.multiple=b.document.multiple=flags&4;a.style.annotationStyleOffset=b.style.annotationStyleOffset=flags&8?4:65;a.view.DrawAnnotation(&a.surface,a.model,a.style,&a.line,2,5,PortAnnotation::PRectangle(0,1.25,100,20.75),sub,static_cast<PortAnnotation::DrawPhase>(phase));b.view.DrawAnnotation(&b.surface,b.model,b.style,&b.line,2,5,OriginalAnnotation::PRectangle(0,1.25,100,20.75),sub,static_cast<OriginalAnnotation::DrawPhase>(phase));if(!Same(a,b))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.style.annotationVisible=Scintilla::AnnotationVisible::Indented;s.style.spaceWidth=7.25;s.style.maxAscent=17.5;s.view.phasesDraw=Scintilla::PhasesDraw::One;s.style.selection.layer=Scintilla::Layer::OverText;s.trace.onDraw=nullptr;}
bool ReentrantFailures(){for(int op=0;op<2;++op)for(int fail=-1;fail<45;++fail){PortAnnotation::Scene a;OriginalAnnotation::Scene b;a.trace.onDraw=Change<PortAnnotation::Scene>;b.trace.onDraw=Change<OriginalAnnotation::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{if(op==0)a.view.DrawFoldDisplayText(&a.surface,a.model,a.style,&a.line,2,5,PortAnnotation::PRectangle(0,1.25,100,20.75),2,12.25,static_cast<PortAnnotation::DrawPhase>(511));else a.view.DrawAnnotation(&a.surface,a.model,a.style,&a.line,2,5,PortAnnotation::PRectangle(0,1.25,100,20.75),3,static_cast<PortAnnotation::DrawPhase>(511));}catch(const std::runtime_error&){ae=true;}try{if(op==0)b.view.DrawFoldDisplayText(&b.surface,b.model,b.style,&b.line,2,5,OriginalAnnotation::PRectangle(0,1.25,100,20.75),2,12.25,static_cast<OriginalAnnotation::DrawPhase>(511));else b.view.DrawAnnotation(&b.surface,b.model,b.style,&b.line,2,5,OriginalAnnotation::PRectangle(0,1.25,100,20.75),3,static_cast<OriginalAnnotation::DrawPhase>(511));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_annotation_reference(){if(!Folds()||!Annotations()||!ReentrantFailures())return false;std::puts("PASS original EditView fold-display and multiline annotation rendering, clipping/row/border geometry and reentrant failures");return true;}
