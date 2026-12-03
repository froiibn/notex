#include <algorithm>
#include <array>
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
namespace PortEol{
#include "edit_view_eol_fixture.inc"
#include "../engine/scintilla_edit_view_eol_native.inc"
#include "../engine/scintilla_edit_view_eol_methods.inc"
}
namespace OriginalEol{
#include "edit_view_eol_fixture.inc"
#include "notex_reference_edit_view_eol.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"EOL event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.text!=y.text||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"EOL event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int flags,int layer,int selected,int representation,int character,int phases){s.style.selection.visible=flags&1;s.model.spaces=flags&2?3:0;s.style.eolAnnotationVisible=flags&4?Scintilla::EOLAnnotationVisible::Boxed:Scintilla::EOLAnnotationVisible::Hidden;s.document.annotation=flags&4;s.model.fold=flags&8;s.style.opaque=flags&8;s.style.selection.layer=static_cast<Scintilla::Layer>(layer);s.model.selected=static_cast<decltype(s.model.selected)>(selected);s.model.reprs->mode=representation;s.model.reprs->representation.appearance=static_cast<Scintilla::RepresentationAppearance>(representation&1?0x11:0);s.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phases);s.view.customDrawWrapMarker=representation&1?Scene::CustomMarker:nullptr;if(character==1)s.line.chars[12]=static_cast<char>(0x80);if(character==2)s.line.chars[12]='A';}
bool Policies(){for(int sub:{0,1})for(int selected=0;selected<3;++selected)for(int layer=0;layer<3;++layer)for(int flags=0;flags<16;++flags)for(int phases=0;phases<3;++phases)for(int representation=0;representation<4;++representation)for(int character=0;character<3;++character){PortEol::Scene a;OriginalEol::Scene b;Set(a,flags,layer,selected,representation,character,phases);Set(b,flags,layer,selected,representation,character,phases);a.view.DrawEOL(&a.surface,a.model,a.style,&a.line,1,5,PortEol::PRectangle(0,1.25,100,20.75),sub,12,4.25,{});b.view.DrawEOL(&b.surface,b.model,b.style,&b.line,1,5,OriginalEol::PRectangle(0,1.25,100,20.75),sub,12,4.25,{});if(!Same(a.trace,b.trace)){std::fprintf(stderr,"EOL case %d/%d/%d/%d/%d/%d/%d\n",sub,selected,layer,flags,phases,representation,character);return false;}}return true;}
bool AllAlphaComponents(){for(unsigned int alpha=0;alpha<256;++alpha)for(bool background:{false,true}){PortEol::Scene a;OriginalEol::Scene b;Set(a,1,1,1,1,0,1);Set(b,1,1,1,1,0,1);a.model.selectionBack=b.model.selectionBack=(alpha<<24)|0x456780;const auto back=background?PortEol::ColourOptional{PortEol::ColourRGBA(static_cast<int>(0xff905623))}:PortEol::ColourOptional{};a.view.DrawEOL(&a.surface,a.model,a.style,&a.line,1,5,PortEol::PRectangle(0,1.25,100,20.75),1,12,4.25,back);b.view.DrawEOL(&b.surface,b.model,b.style,&b.line,1,5,OriginalEol::PRectangle(0,1.25,100,20.75),1,12,4.25,back);if(!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.style.selection.layer=Scintilla::Layer::OverText;s.view.phasesDraw=Scintilla::PhasesDraw::One;s.line.numCharsInLine=15;s.trace.onDraw=nullptr;}
template<typename Scene>void Wrap(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.view.customDrawWrapMarker=Scene::OtherMarker;s.trace.onWrap=nullptr;}
bool ReentrantFailures(){for(int sub:{0,1})for(bool change:{false,true})for(int fail=-1;fail<90;++fail){PortEol::Scene a;OriginalEol::Scene b;Set(a,15,1,1,3,0,1);Set(b,15,1,1,3,0,1);if(change){a.trace.onDraw=Change<PortEol::Scene>;b.trace.onDraw=Change<OriginalEol::Scene>;a.trace.onWrap=Wrap<PortEol::Scene>;b.trace.onWrap=Wrap<OriginalEol::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.DrawEOL(&a.surface,a.model,a.style,&a.line,1,5,PortEol::PRectangle(0,1.25,100,20.75),sub,12,4.25,PortEol::ColourRGBA(0x31557698));}catch(const std::runtime_error&){ae=true;}try{b.view.DrawEOL(&b.surface,b.model,b.style,&b.line,1,5,OriginalEol::PRectangle(0,1.25,100,20.75),sub,12,4.25,OriginalEol::ColourRGBA(0x31557698));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_eol_reference(){if(!Policies()||!AllAlphaComponents()||!ReentrantFailures())return false;std::puts("PASS original EditView EOL/virtual selections, representations, alpha layers, wrap markers and reentrant failures");return true;}

