#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortGuides{
#include "edit_view_guides_fixture.inc"
#include "../engine/scintilla_edit_view_guides_native.inc"
#include "../engine/scintilla_edit_view_guides_methods.inc"
}
namespace OriginalGuides{
#include "edit_view_guides_fixture.inc"
#include "notex_reference_edit_view_guides.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"guides event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom||x.lastX!=y.lastX||x.lastY!=y.lastY){std::fprintf(stderr,"guides event %zu op%d/%d args%td/%td\n",i,x.operation,y.operation,x.first,y.first);return false;}}return true;}
bool Arrows(){for(double left:{-5.75,0.,1.25,10.5})for(double right:{-3.,0.,3.75,10.,50.})for(double bottom:{0.,5.5,11.25,30.})for(double width:{0.5,1.,2.,3.75})for(int mode=0;mode<4;++mode){PortGuides::Scene a;OriginalGuides::Scene b;a.style.tabDrawMode=b.style.tabDrawMode=static_cast<Scintilla::TabDrawMode>(mode);const PortGuides::PRectangle rect(left,1.25,right,bottom);const PortGuides::Stroke stroke(PortGuides::ColourRGBA(0x12345678),width);PortGuides::DrawTabArrow(&a.surface,rect,4,a.style,stroke);OriginalGuides::DrawTabArrow(&b.surface,rect,4,b.style,stroke);if(!Same(a.trace,b.trace))return false;}return true;}
bool Indentation(){for(int mode=0;mode<4;++mode)for(int line:{0,1,2,3,5,6,7,9,25})for(int sub:{0,1})for(int visible:{0,1})for(int flags=0;flags<8;++flags){PortGuides::Scene a;OriginalGuides::Scene b;a.style.viewIndentationGuides=b.style.viewIndentationGuides=static_cast<Scintilla::IndentView>(mode);a.document.headerLine=b.document.headerLine=flags&1?2:-1;a.document.indentSize=b.document.indentSize=flags&2?2:4;a.style.lineHeight=b.style.lineHeight=flags&4?12:13;a.view.DrawIndentGuidesOverEmpty(&a.surface,a.model,a.style,&a.line,line,7,PortGuides::PRectangle(0,1,80,20),sub,visible);b.view.DrawIndentGuidesOverEmpty(&b.surface,b.model,b.style,&b.line,line,7,OriginalGuides::PRectangle(0,1,80,20),sub,visible);if(!Same(a.trace,b.trace))return false;}return true;}
bool Colours(){for(unsigned int colour=0;colour<0x1000000;++colour){const PortGuides::ColourRGBA value(static_cast<int>(colour|0x79000000));if(PortGuides::InvertedLight(value)!=OriginalGuides::InvertedLight(value)){std::fprintf(stderr,"inverted colour %u\n",colour);return false;}}return true;}
template<typename Scene>void Change(void*opaque){auto&s=*static_cast<Scene *>(opaque);s.document.indentSize=2;s.style.spaceWidth=4.75;s.style.tabDrawMode=Scintilla::TabDrawMode::StrikeOut;s.trace.onDraw=nullptr;}
bool FailuresAndMutation(){for(int op=0;op<2;++op)for(int fail=-1;fail<60;++fail){PortGuides::Scene a;OriginalGuides::Scene b;a.trace.onDraw=Change<PortGuides::Scene>;b.trace.onDraw=Change<OriginalGuides::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{if(op==0)a.view.DrawIndentGuidesOverEmpty(&a.surface,a.model,a.style,&a.line,5,7,PortGuides::PRectangle(0,1,80,20),0,1);else PortGuides::DrawTabArrow(&a.surface,PortGuides::PRectangle(0,1,80,20),4,a.style,PortGuides::Stroke(PortGuides::ColourRGBA(1),1));}catch(const std::runtime_error&){ae=true;}try{if(op==0)b.view.DrawIndentGuidesOverEmpty(&b.surface,b.model,b.style,&b.line,5,7,OriginalGuides::PRectangle(0,1,80,20),0,1);else OriginalGuides::DrawTabArrow(&b.surface,OriginalGuides::PRectangle(0,1,80,20),4,b.style,OriginalGuides::Stroke(OriginalGuides::ColourRGBA(1),1));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_guides_reference(){if(!Arrows()||!Indentation()||!Colours()||!FailuresAndMutation())return false;std::puts("PASS original EditView indent look-ahead/copy, tab arrows, all RGB print inversion and reentrant exceptions");return true;}
