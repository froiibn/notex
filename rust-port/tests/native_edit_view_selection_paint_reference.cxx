#include <algorithm>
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
namespace PortSelectionPaint{
#include "edit_view_selection_paint_fixture.inc"
#include "../engine/scintilla_edit_view_selection_paint_native.inc"
#include "../engine/scintilla_edit_view_selection_paint_methods.inc"
}
namespace OriginalSelectionPaint{
#include "edit_view_selection_paint_fixture.inc"
#include "notex_reference_edit_view_selection_paint.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"selection paint event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto &x=a.events[i];const auto &y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"selection paint event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
bool Policies(){for(bool bidi:{false,true})for(bool empty:{false,true})for(bool null:{false,true})for(int sub:{0,1,2})for(int first:{0,4,8})for(int last:{8,16})for(int x:{-30,0,20})for(double indent:{0.,5.75})for(int layer=0;layer<3;++layer){PortSelectionPaint::Scene a;OriginalSelectionPaint::Scene b;a.model.bidi=b.model.bidi=bidi;a.surface.nullLayout=b.surface.nullLayout=null;a.line.wrapIndent=b.line.wrapIndent=indent;if(empty){a.model.sel.ranges.clear();b.model.sel.ranges.clear();}PortSelectionPaint::DrawTranslucentSelection(&a.surface,a.model,a.style,&a.line,1,x,PortSelectionPaint::PRectangle(0,1,80,20),sub,PortSelectionPaint::ForwardRange(first,last),2,static_cast<Scintilla::Layer>(layer));OriginalSelectionPaint::DrawTranslucentSelection(&b.surface,b.model,b.style,&b.line,1,x,OriginalSelectionPaint::PRectangle(0,1,80,20),sub,OriginalSelectionPaint::ForwardRange(first,last),2,static_cast<Scintilla::Layer>(layer));if(!Same(a.trace,b.trace)){std::fprintf(stderr,"selection case %d/%d/%d/%d/%d/%d/%d/%f/%d\n",bidi,empty,null,sub,first,last,x,indent,layer);return false;}}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.model.sel.ranges.pop_back();s.style.styles[4].spaceWidth=9.75;s.line.wrapIndent=0;s.trace.onFill=nullptr;}
bool ReentrantFailures(){for(bool bidi:{false,true})for(int fail=-1;fail<85;++fail){PortSelectionPaint::Scene a;OriginalSelectionPaint::Scene b;a.model.bidi=b.model.bidi=bidi;a.trace.onFill=Change<PortSelectionPaint::Scene>;b.trace.onFill=Change<OriginalSelectionPaint::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortSelectionPaint::DrawTranslucentSelection(&a.surface,a.model,a.style,&a.line,1,5,PortSelectionPaint::PRectangle(0,1,80,20),2,PortSelectionPaint::ForwardRange(4,16),2,Scintilla::Layer::UnderText);}catch(const std::runtime_error&){ae=true;}try{OriginalSelectionPaint::DrawTranslucentSelection(&b.surface,b.model,b.style,&b.line,1,5,OriginalSelectionPaint::PRectangle(0,1,80,20),2,OriginalSelectionPaint::ForwardRange(4,16),2,Scintilla::Layer::UnderText);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_selection_paint_reference(){if(!Policies()||!ReentrantFailures())return false;std::puts("PASS original EditView translucent selection/virtual space, bidi intervals and lifetimes, reentrant mutation and exceptions");return true;}
