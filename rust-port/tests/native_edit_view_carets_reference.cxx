#include <algorithm>
#include <array>
#include <cmath>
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
namespace PortCarets{
#include "edit_view_carets_fixture.inc"
#include "../engine/scintilla_edit_view_carets_native.inc"
#include "../engine/scintilla_edit_view_carets_methods.inc"
}
namespace OriginalCarets{
#include "edit_view_carets_fixture.inc"
#include "notex_reference_edit_view_carets.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"carets event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"carets event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int flags,int shape,bool visible,bool ime){s.model.posDrag.position=flags&1?105:-1;s.style.selection.visible=flags&2;s.style.inside=flags&4;s.model.caret.active=flags&8;s.model.caret.on=flags&16;s.view.additionalCaretsBlink=flags&32;s.view.additionalCaretsVisible=visible;s.view.imeCaretBlockOverride=ime;s.style.shape=static_cast<decltype(s.style.shape)>(shape);}
bool Policies(){for(bool bidi:{false,true})for(int flags=0;flags<64;++flags)for(int shape=0;shape<4;++shape)for(int sub:{0,1})for(bool visible:{false,true})for(bool ime:{false,true}){PortCarets::Scene a;OriginalCarets::Scene b;Set(a,flags,shape,visible,ime);Set(b,flags,shape,visible,ime);a.model.bidi=b.model.bidi=bidi;a.view.DrawCarets(&a.surface,a.model,a.style,&a.line,1,7,PortCarets::PRectangle(0,1.25,100,20.75),sub);b.view.DrawCarets(&b.surface,b.model,b.style,&b.line,1,7,OriginalCarets::PRectangle(0,1.25,100,20.75),sub);if(!Same(a.trace,b.trace)){std::fprintf(stderr,"carets case %d/%d/%d/%d/%d/%d\n",bidi,flags,shape,sub,visible,ime);return false;}}return true;}
bool EmptyAndBarSelections(){for(bool empty:{false,true})for(bool drag:{false,true})for(bool bar:{false,true})for(bool ime:{false,true})for(bool over:{false,true}){PortCarets::Scene a;OriginalCarets::Scene b;Set(a,30|(drag?1:0),3,true,ime);Set(b,30|(drag?1:0),3,true,ime);a.view.drawOverstrikeCaret=b.view.drawOverstrikeCaret=bar;a.model.inOverstrike=b.model.inOverstrike=over;if(empty){a.model.sel.ranges.clear();b.model.sel.ranges.clear();}a.view.DrawCarets(&a.surface,a.model,a.style,&a.line,1,7,PortCarets::PRectangle(0,1.25,100,20.75),0);b.view.DrawCarets(&b.surface,b.model,b.style,&b.line,1,7,OriginalCarets::PRectangle(0,1.25,100,20.75),0);if(!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.model.sel.ranges.pop_back();s.view.additionalCaretsVisible=false;s.view.additionalCaretsBlink=true;s.trace.onDraw=nullptr;}
template<typename Scene>void ChangeOnDrop(void *opaque){auto&s=*static_cast<Scene *>(opaque);s.line.wrapIndent=0;s.trace.onDrop=nullptr;}
bool ReentrantFailures(){for(bool bidi:{false,true})for(int fail=-1;fail<110;++fail){PortCarets::Scene a;OriginalCarets::Scene b;Set(a,30,2,true,false);Set(b,30,2,true,false);a.model.bidi=b.model.bidi=bidi;a.trace.onDraw=Change<PortCarets::Scene>;b.trace.onDraw=Change<OriginalCarets::Scene>;a.trace.onDrop=ChangeOnDrop<PortCarets::Scene>;b.trace.onDrop=ChangeOnDrop<OriginalCarets::Scene>;a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.DrawCarets(&a.surface,a.model,a.style,&a.line,1,7,PortCarets::PRectangle(0,1.25,100,20.75),0);}catch(const std::runtime_error&){ae=true;}try{b.view.DrawCarets(&b.surface,b.model,b.style,&b.line,1,7,OriginalCarets::PRectangle(0,1.25,100,20.75),0);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_carets_reference(){if(!Policies()||!EmptyAndBarSelections()||!ReentrantFailures())return false;std::puts("PASS original EditView all caret selection/blink/shape/virtual-space/bidi policies, lifetimes and reentrant failures");return true;}
