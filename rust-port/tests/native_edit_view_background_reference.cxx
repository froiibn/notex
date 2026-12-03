#include <algorithm>
#include <array>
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
namespace PortBackground{
#include "edit_view_background_fixture.inc"
#include "../engine/scintilla_edit_view_background_native.inc"
#include "../engine/scintilla_edit_view_background_methods.inc"
}
namespace OriginalBackground{
#include "edit_view_background_fixture.inc"
#include "notex_reference_edit_view_background.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"background event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto &x=a.events[i];const auto &y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"background event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
bool Curses(){for(int caret:{103,104,109,110})for(int anchor:{103,104,109,110})for(int space:{0,3})for(int position=101;position<112;++position)for(bool inside:{false,true}){PortBackground::Scene a;OriginalBackground::Scene b;a.model.sel.main.caret={caret,space};b.model.sel.main.caret={caret,space};a.model.sel.main.anchor={anchor,0};b.model.sel.main.anchor={anchor,0};a.style.caretInside=b.style.caretInside=inside;if(static_cast<int>(PortBackground::CharacterInCursesSelection(position,a.model,a.style))!=static_cast<int>(OriginalBackground::CharacterInCursesSelection(position,b.model,b.style))||!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Set(Scene&s,int flags,int white,int tab){s.style.selectionDrawn=flags&1;s.style.whitespaceDrawn=flags&2;s.style.selection.visible=flags&4;s.style.caret.style=flags&8?Scintilla::CaretStyle::Curses:Scintilla::CaretStyle::Line;s.style.viewWhitespace=static_cast<Scintilla::WhiteSpace>(white);s.style.tabDrawMode=static_cast<Scintilla::TabDrawMode>(tab);}
bool Policies(){for(int flags=0;flags<16;++flags)for(int white=0;white<4;++white)for(int tab=0;tab<3;++tab)for(int sub:{0,1})for(int x:{-80,-20,0,15,40})for(bool back:{false,true}){PortBackground::Scene a;OriginalBackground::Scene b;Set(a,flags,white,tab);Set(b,flags,white,tab);const auto background=back?PortBackground::ColourOptional{PortBackground::ColourRGBA(0x31415926)}:PortBackground::ColourOptional{};PortBackground::DrawBackground(&a.surface,a.model,a.style,&a.line,x,PortBackground::PRectangle(0,1,30,20),sub,PortBackground::ForwardRange(0,15),100,background);OriginalBackground::DrawBackground(&b.surface,b.model,b.style,&b.line,x,OriginalBackground::PRectangle(0,1,30,20),sub,OriginalBackground::ForwardRange(0,15),100,background);if(!Same(a.trace,b.trace)){std::fprintf(stderr,"background case %d/%d/%d/%d/%d/%d\n",flags,white,tab,sub,x,back);return false;}}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.style.viewWhitespace=Scintilla::WhiteSpace::VisibleOnlyInIndent;s.style.tabDrawMode=Scintilla::TabDrawMode::ControlChar;s.style.selection.visible=false;s.line.chars[4]='x';s.trace.onFill=nullptr;}
bool ReentrantFailures(){for(int fail=-1;fail<70;++fail){PortBackground::Scene a;OriginalBackground::Scene b;a.trace.onFill=Change<PortBackground::Scene>;b.trace.onFill=Change<OriginalBackground::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortBackground::DrawBackground(&a.surface,a.model,a.style,&a.line,0,PortBackground::PRectangle(0,1,100,20),0,PortBackground::ForwardRange(0,15),100,{});}catch(const std::runtime_error&){ae=true;}try{OriginalBackground::DrawBackground(&b.surface,b.model,b.style,&b.line,0,OriginalBackground::PRectangle(0,1,100,20),0,OriginalBackground::ForwardRange(0,15),100,{});}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_background_reference(){if(!Curses()||!Policies()||!ReentrantFailures())return false;std::puts("PASS original EditView segmented backgrounds, tabs/whitespace/selection boundaries, clipping and reentrant exceptions");return true;}
