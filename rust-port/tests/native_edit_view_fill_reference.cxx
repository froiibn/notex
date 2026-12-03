#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <map>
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
namespace PortFill{
#include "edit_view_fill_fixture.inc"
#include "../engine/scintilla_edit_view_fill_native.inc"
#include "../engine/scintilla_edit_view_fill_methods.inc"
}
namespace OriginalFill{
#include "edit_view_fill_fixture.inc"
#include "notex_reference_edit_view_fill.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"fill event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto &x=a.events[i];const auto &y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom||x.y!=y.y||x.text!=y.text){std::fprintf(stderr,"fill event %zu op%d/%d arg%td/%td\n",i,x.operation,y.operation,x.first,y.first);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int mask,int flags){s.model.primarySelection=(flags&1)!=0;s.model.hasFocus=(flags&2)!=0;constexpr Scintilla::Element elements[]={Scintilla::Element::SelectionBack,Scintilla::Element::SelectionAdditionalBack,Scintilla::Element::SelectionSecondaryBack,Scintilla::Element::SelectionInactiveAdditionalBack,Scintilla::Element::SelectionInactiveBack,Scintilla::Element::SelectionText,Scintilla::Element::SelectionAdditionalText,Scintilla::Element::SelectionSecondaryText,Scintilla::Element::SelectionInactiveAdditionalText,Scintilla::Element::SelectionInactiveText,Scintilla::Element::HotSpotActiveBack};for(size_t i=0;i<11;++i)if(mask&(1u<<(i%5)))s.style.elements.emplace(elements[i],Scintilla::Internal::ColourRGBA(static_cast<int>(0x31415926u+i*0x100)) );}
bool Selection(){for(int selected=0;selected<4;++selected)for(int flags=0;flags<4;++flags)for(int mask=0;mask<32;++mask){PortFill::Scene a;OriginalFill::Scene b;Set(a,mask,flags);Set(b,mask,flags);if(PortFill::SelectionBackground(a.model,a.style,static_cast<PortFill::InSelection>(selected))!=OriginalFill::SelectionBackground(b.model,b.style,static_cast<OriginalFill::InSelection>(selected))||!Same(a.trace,b.trace))return false;a.trace.events.clear();b.trace.events.clear();if(PortFill::SelectionForeground(a.model,a.style,static_cast<PortFill::InSelection>(selected))!=OriginalFill::SelectionForeground(b.model,b.style,static_cast<OriginalFill::InSelection>(selected))||!Same(a.trace,b.trace))return false;}return true;}
bool Background(){for(int selected=0;selected<3;++selected)for(int flags=0;flags<4;++flags)for(int layer=0;layer<3;++layer)for(int edge:{0,2})for(int style:{4,32,34,35})for(int position:{-1,0,3,9,12,15})for(int mask:{0,31}){PortFill::Scene a;OriginalFill::Scene b;Set(a,mask,3);Set(b,mask,3);a.style.selection.layer=b.style.selection.layer=static_cast<Scintilla::Layer>(layer);a.style.edgeState=b.style.edgeState=static_cast<Scintilla::EdgeVisualStyle>(edge);const auto back=flags&1?PortFill::ColourOptional{PortFill::ColourRGBA(0x12345678)}:PortFill::ColourOptional{};const auto x=PortFill::TextBackground(a.model,a.style,&a.line,back,static_cast<PortFill::InSelection>(selected),flags&2,style,position);const auto y=OriginalFill::TextBackground(b.model,b.style,&b.line,back,static_cast<OriginalFill::InSelection>(selected),flags&2,style,position);if(x!=y||!Same(a.trace,b.trace))return false;}return true;}
struct PortContext{PortFill::Scene*scene;};struct OriginalContext{OriginalFill::Scene*scene;};template<typename Context>void Change(void*opaque){auto &s=*static_cast<Context*>(opaque)->scene;s.style.maxAscent=19.25;s.style.styles[36].capitalHeight=13.75;s.style.selection.layer=Scintilla::Layer::OverText;}
bool BlobsAndFailure(){for(int rectangle=0;rectangle<3;++rectangle)for(bool fill:{false,true})for(int fail=-1;fail<8;++fail){PortFill::Scene a;OriginalFill::Scene b;PortContext ac{&a};OriginalContext bc{&b};a.trace.onFill=Change<PortContext>;b.trace.onFill=Change<OriginalContext>;a.trace.context=&ac;b.trace.context=&bc;a.trace.fail=b.trace.fail=fail;const PortFill::PRectangle rect(3.25,4.75,rectangle==0?3.25:20.25,rectangle==1?4.75:30.75);bool ae=false,be=false;try{PortFill::DrawTextBlob(&a.surface,a.style,rect,"Ctrl",PortFill::ColourRGBA(0x91234567),PortFill::ColourRGBA(0x12345678),fill);}catch(const std::runtime_error&){ae=true;}try{OriginalFill::DrawTextBlob(&b.surface,b.style,rect,"Ctrl",OriginalFill::ColourRGBA(0x91234567),OriginalFill::ColourRGBA(0x12345678),fill);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
bool Remainders(){for(int selected=0;selected<3;++selected)for(int flags=0;flags<16;++flags)for(int layer=0;layer<3;++layer)for(int line:{0,4,5})for(int sub:{1,2,3})for(double left:{-10.,7.5,40.}){PortFill::Scene a;OriginalFill::Scene b;Set(a,31,flags&3);Set(b,31,flags&3);a.model.selected=static_cast<PortFill::InSelection>(selected);b.model.selected=static_cast<OriginalFill::InSelection>(selected);a.style.selection.layer=b.style.selection.layer=static_cast<Scintilla::Layer>(layer);a.style.selection.visible=b.style.selection.visible=flags&4;a.style.selection.eolFilled=b.style.selection.eolFilled=flags&8;if(flags&2)a.style.background=b.style.background=PortFill::ColourRGBA(0x62345678);a.line.lastStyle=b.line.lastStyle=flags&1?3:4;PortFill::FillLineRemainder(&a.surface,a.model,a.style,&a.line,line,PortFill::PRectangle(0,1,30,20),left,sub);OriginalFill::FillLineRemainder(&b.surface,b.model,b.style,&b.line,line,OriginalFill::PRectangle(0,1,30,20),left,sub);if(!Same(a.trace,b.trace))return false;}return true;}
bool RemainderFailuresAndReentrancy(){for(int fail=-1;fail<14;++fail){PortFill::Scene a;OriginalFill::Scene b;Set(a,31,3);Set(b,31,3);a.model.selected=PortFill::inMain;b.model.selected=OriginalFill::inMain;PortContext ac{&a};OriginalContext bc{&b};a.trace.onFill=Change<PortContext>;b.trace.onFill=Change<OriginalContext>;a.trace.context=&ac;b.trace.context=&bc;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortFill::FillLineRemainder(&a.surface,a.model,a.style,&a.line,0,PortFill::PRectangle(0,1,30,20),5,2);}catch(const std::runtime_error&){ae=true;}try{OriginalFill::FillLineRemainder(&b.surface,b.model,b.style,&b.line,0,OriginalFill::PRectangle(0,1,30,20),5,2);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_fill_reference(){if(!Selection()||!Background()||!BlobsAndFailure()||!Remainders()||!RemainderFailuresAndReentrancy())return false;std::puts("PASS original EditView selection/hotspot/edge palettes, text blobs and line remainder rendering, reentrant callbacks and failures");return true;}
