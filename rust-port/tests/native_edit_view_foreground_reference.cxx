#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortForeground{
#include "edit_view_foreground_fixture.inc"
#include "../engine/scintilla_edit_view_foreground_native.inc"
#include "../engine/scintilla_edit_view_foreground_methods.inc"
}
namespace OriginalForeground{
#include "edit_view_foreground_fixture.inc"
#include "notex_reference_edit_view_foreground.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"foreground event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.text!=y.text||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"foreground event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int flags,int phase,int whitespace,int tab,int appearance){s.style.selection.visible=flags&1;s.style.selectionBack=flags&2;s.style.whitespaceBack=flags&4;s.style.selectionText=flags&8;s.style.indicatorsSetFore=flags&16;s.style.caret.style=flags&8?Scintilla::CaretStyle::Curses:Scintilla::CaretStyle::Line;s.view.phasesDraw=static_cast<Scintilla::PhasesDraw>(phase);s.style.viewWhitespace=static_cast<Scintilla::WhiteSpace>(whitespace);s.style.tabDrawMode=static_cast<Scintilla::TabDrawMode>(tab);s.line.repr.appearance=static_cast<Scintilla::RepresentationAppearance>(appearance);s.view.customDrawTabArrow=flags&4?Scene::CustomArrow:nullptr;}
bool Policies(){for(int flags=0;flags<32;++flags)for(int phase=0;phase<3;++phase)for(int white=0;white<4;++white)for(int tab=0;tab<3;++tab)for(int appearance:{0,1,16,17})for(int sub:{0,1}){PortForeground::Scene a;OriginalForeground::Scene b;Set(a,flags,phase,white,tab,appearance);Set(b,flags,phase,white,tab,appearance);a.view.DrawForeground(&a.surface,a.model,a.style,&a.line,0,PortForeground::PRectangle(0,1.25,120,20.75),sub,1,PortForeground::ForwardRange(0,20),100,{});b.view.DrawForeground(&b.surface,b.model,b.style,&b.line,0,OriginalForeground::PRectangle(0,1.25,120,20.75),sub,1,OriginalForeground::ForwardRange(0,20),100,{});if(!Same(a.trace,b.trace)){std::fprintf(stderr,"foreground case %d/%d/%d/%d/%d/%d\n",flags,phase,white,tab,appearance,sub);return false;}}return true;}
bool SymbolsAndClipping(){for(int symbol:{0,33,256})for(int x:{-100,-20,0,30,300})for(int phase=0;phase<3;++phase)for(int tab=0;tab<3;++tab){PortForeground::Scene a;OriginalForeground::Scene b;Set(a,31,phase,1,tab,17);Set(b,31,phase,1,tab,17);a.style.controlCharSymbol=b.style.controlCharSymbol=symbol;a.view.DrawForeground(&a.surface,a.model,a.style,&a.line,x,PortForeground::PRectangle(0,1.25,120,20.75),0,1,PortForeground::ForwardRange(0,20),100,{});b.view.DrawForeground(&b.surface,b.model,b.style,&b.line,x,OriginalForeground::PRectangle(0,1.25,120,20.75),0,1,OriginalForeground::ForwardRange(0,20),100,{});if(!Same(a.trace,b.trace))return false;}return true;}
bool IndicatorVariants(){for(int mode=0;mode<16;++mode)for(int hover:{100,105,112,130})for(bool selected:{false,true})for(bool element:{false,true}){PortForeground::Scene a;OriginalForeground::Scene b;Set(a,16|static_cast<int>(selected),1,1,0,1);Set(b,16|static_cast<int>(selected),1,1,0,1);a.style.hasElementColour=b.style.hasElementColour=element;a.model.hoverIndicatorPos=b.model.hoverIndicatorPos=hover;for(size_t index=0;index<2;++index){a.style.indicators[index].dynamic=b.style.indicators[index].dynamic=mode&8;a.style.indicators[index].sacNormal.style=b.style.indicators[index].sacNormal.style=mode&1?Scintilla::IndicatorStyle::TextFore:Scintilla::IndicatorStyle::Plain;a.style.indicators[index].sacHover.style=b.style.indicators[index].sacHover.style=mode&2?Scintilla::IndicatorStyle::ExplorerLink:Scintilla::IndicatorStyle::TextFore;a.style.indicators[index].attributes=b.style.indicators[index].attributes=mode&4?Scintilla::IndicFlag::ValueFore:Scintilla::IndicFlag::None;}a.view.DrawForeground(&a.surface,a.model,a.style,&a.line,0,PortForeground::PRectangle(0,1.25,120,20.75),0,1,PortForeground::ForwardRange(0,20),100,{});b.view.DrawForeground(&b.surface,b.model,b.style,&b.line,0,OriginalForeground::PRectangle(0,1.25,120,20.75),0,1,OriginalForeground::ForwardRange(0,20),100,{});if(!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void DrawChange(void*opaque){auto&s=*static_cast<Scene*>(opaque);s.style.maxAscent=17.25;s.style.lineHeight=9;s.style.whitespaceSize=4;s.style.viewIndentationGuides=Scintilla::IndentView::None;s.style.selection.visible=false;s.view.phasesDraw=Scintilla::PhasesDraw::One;s.trace.onDraw=nullptr;}
template<typename Scene>void QueryChange(void*opaque){auto&s=*static_cast<Scene*>(opaque);s.savedFonts.push_back(s.style.styles[2].font);s.style.styles[2].font=std::make_shared<std::remove_reference_t<decltype(*s.style.styles[2].font)>>();s.style.styles[2].font->identity=99;s.style.styles[2].visible=false;std::strcpy(s.style.styles[2].invisibleRepresentation,"hide");s.trace.onQuery=nullptr;}
bool ReentrantFailures(){for(bool change:{false,true})for(int fail=-1;fail<180;++fail){PortForeground::Scene a;OriginalForeground::Scene b;Set(a,31,0,1,0,17);Set(b,31,0,1,0,17);if(change){a.trace.onDraw=DrawChange<PortForeground::Scene>;b.trace.onDraw=DrawChange<OriginalForeground::Scene>;a.trace.onQuery=QueryChange<PortForeground::Scene>;b.trace.onQuery=QueryChange<OriginalForeground::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.DrawForeground(&a.surface,a.model,a.style,&a.line,0,PortForeground::PRectangle(0,1.25,120,20.75),0,1,PortForeground::ForwardRange(0,20),100,PortForeground::ColourRGBA(0x21345678));}catch(const std::runtime_error&){ae=true;}try{b.view.DrawForeground(&b.surface,b.model,b.style,&b.line,0,OriginalForeground::PRectangle(0,1.25,120,20.75),0,1,OriginalForeground::ForwardRange(0,20),100,OriginalForeground::ColourRGBA(0x21345678));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
bool ResourceRelease(){for(int mask=0;mask<8;++mask){PortForeground::Scene a;OriginalForeground::Scene b;if(mask&1){a.view.pixmapLine.reset();b.view.pixmapLine.reset();}if(mask&2){a.view.pixmapIndentGuide.reset();b.view.pixmapIndentGuide.reset();}if(mask&4){a.view.pixmapIndentGuideHighlight.reset();b.view.pixmapIndentGuideHighlight.reset();}a.trace.events.clear();b.trace.events.clear();a.view.DropGraphics();b.view.DropGraphics();if(!Same(a.trace,b.trace)||a.view.pixmapLine||a.view.pixmapIndentGuide||a.view.pixmapIndentGuideHighlight||b.view.pixmapLine||b.view.pixmapIndentGuide||b.view.pixmapIndentGuideHighlight||static_cast<int>(a.view.singlesState)!=0||static_cast<int>(b.view.singlesState)!=0)return false;a.view.singlesState=PortForeground::EditView::SinglesState::impossible;b.view.singlesState=OriginalForeground::EditView::SinglesState::impossible;a.view.InvalidateSingles();b.view.InvalidateSingles();if(static_cast<int>(a.view.singlesState)!=static_cast<int>(b.view.singlesState))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_foreground_reference(){if(!Policies()||!SymbolsAndClipping()||!IndicatorVariants()||!ReentrantFailures()||!ResourceRelease())return false;std::puts("PASS original EditView full foreground colours/glyphs/whitespace/guides/indicators, font snapshots, resource invalidation and reentrant failures");return true;}

