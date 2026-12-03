#include <algorithm>
#include <atomic>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Debugging.h"
namespace PortLayout{
#include "edit_view_layout_fixture.inc"
#include "../engine/scintilla_edit_view_layout_native.inc"
#include "../engine/scintilla_edit_view_layout_methods.inc"
}
namespace OriginalLayout{
#include "edit_view_layout_fixture.inc"
#include "notex_reference_edit_view_layout.inc"
}
namespace{
template<typename Scene>void Set(Scene&s,int validity,int eol,int force,int flags,int mode,int width){s.line.validity=static_cast<decltype(s.line.validity)>(validity);s.style.viewEOL=eol!=0;s.style.someStylesForceCase=force!=0;s.style.wrap.visualFlags=static_cast<Scintilla::WrapVisualFlag>(flags);s.style.wrap.indentMode=static_cast<Scintilla::WrapIndentMode>(mode);s.style.edgeState=force?Scintilla::EdgeVisualStyle::Background:Scintilla::EdgeVisualStyle::None;for(size_t i=0;i<s.style.styles.size();++i)s.style.styles[i].caseForce=static_cast<decltype(s.style.styles[i].caseForce)>(force);s.line.numCharsBeforeEOL=std::max<int>(0,static_cast<int>(s.document.text.length())-2);s.line.numCharsInLine=eol?static_cast<int>(s.document.text.length()):s.line.numCharsBeforeEOL;s.line.widthLine=width;char previous=0;for(size_t i=0;i<s.document.text.length();++i){const char ch=s.document.text[i];s.line.chars[i]=CaseForce(s.style.styles[s.document.styles[i]].caseForce,ch,previous);s.line.styles[i]=s.document.styles[i];previous=ch;}s.line.styles[s.line.numCharsInLine]=s.document.styles.empty()?0:s.document.styles.back();s.line.chars[s.line.numCharsInLine]=0;}
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"layout accessor count %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto &x=a.trace.events[i];const auto &y=b.trace.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real){std::fprintf(stderr,"layout event %zu operation %d/%d args %td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}if(a.line.numCharsInLine!=b.line.numCharsInLine||a.line.numCharsBeforeEOL!=b.line.numCharsBeforeEOL||a.line.edgeColumn!=b.line.edgeColumn||a.line.widthLine!=b.line.widthLine||a.line.lines!=b.line.lines||a.line.wrapIndent!=b.line.wrapIndent||static_cast<int>(a.line.validity)!=static_cast<int>(b.line.validity)||a.line.positions!=b.line.positions||a.line.xHighlightGuide!=b.line.xHighlightGuide||!std::equal(a.line.chars.get(),a.line.chars.get()+4097,b.line.chars.get())||!std::equal(a.line.styles.get(),a.line.styles.get()+4097,b.line.styles.get())){std::fprintf(stderr,"layout state mismatch\n");return false;}return true;}
bool Policies(){for(int length:{0,1,2,17,300,2001,3200})for(int validity=0;validity<4;++validity)for(int mode=0;mode<4;++mode)for(int width:{1,20,60,600,0x7ffffff})for(int flags=0;flags<4;++flags)for(int state=0;state<8;++state){PortLayout::Scene a(length);OriginalLayout::Scene b(length);const int eol=state&1,force=(state>>1)&3;Set(a,validity,eol,force,flags,mode,width);Set(b,validity,eol,force,flags,mode,width);a.surface.safe=b.surface.safe=(state&4)==0;a.view.singlesState=static_cast<PortLayout::EditView::SinglesState>(state%3);b.view.singlesState=static_cast<OriginalLayout::EditView::SinglesState>(state%3);PortLayout::threadsTrace=&a.trace;OriginalLayout::threadsTrace=&b.trace;a.view.LayoutLine(a.model,&a.surface,a.style,&a.line,width,(state&2)!=0);b.view.LayoutLine(b.model,&b.surface,b.style,&b.line,width,(state&2)!=0);if(!Same(a,b)){std::fprintf(stderr,"layout case %d/%d/%d/%d/%d/%d\n",length,validity,mode,width,flags,state);return false;}}return true;}
template<typename Scene>void ChangeOnDrop(void *opaque){auto &scene=*static_cast<Scene *>(opaque);scene.line.validity=static_cast<decltype(scene.line.validity)>(3);scene.line.widthLine=40;scene.line.wrapIndent=77;scene.style.wrap.visualFlags=Scintilla::WrapVisualFlag::Start;}
bool WorkerAndDestructorPolicy(){for(unsigned int threads:{0,1,2,8})for(bool safe:{false,true})for(bool multi:{false,true}){
 PortLayout::Scene a(3200);OriginalLayout::Scene b(3200);Set(a,0,0,0,0,0,60);Set(b,0,0,0,0,0,60);a.view.maxLayoutThreads=b.view.maxLayoutThreads=threads;a.surface.safe=b.surface.safe=safe;PortLayout::threadsTrace=&a.trace;OriginalLayout::threadsTrace=&b.trace;a.view.LayoutLine(a.model,&a.surface,a.style,&a.line,40,multi);b.view.LayoutLine(b.model,&b.surface,b.style,&b.line,40,multi);if(!Same(a,b))return false;
 }
 PortLayout::Scene a(37);OriginalLayout::Scene b(37);Set(a,0,0,0,0,0,60);Set(b,0,0,0,0,0,60);a.trace.onDrop=ChangeOnDrop<PortLayout::Scene>;b.trace.onDrop=ChangeOnDrop<OriginalLayout::Scene>;a.trace.dropContext=&a;b.trace.dropContext=&b;PortLayout::threadsTrace=&a.trace;OriginalLayout::threadsTrace=&b.trace;a.view.LayoutLine(a.model,&a.surface,a.style,&a.line,40,false);b.view.LayoutLine(b.model,&b.surface,b.style,&b.line,40,false);return Same(a,b);
}
bool StaleAndFailures(){for(int mutation=0;mutation<4;++mutation)for(int fail=-1;fail<100;++fail){PortLayout::Scene a(37);OriginalLayout::Scene b(37);Set(a,1,0,3,3,3,60);Set(b,1,0,3,3,3,60);if(mutation==0)a.line.chars[2]=b.line.chars[2]='!';if(mutation==1)a.line.styles[2]=b.line.styles[2]=17;if(mutation==2)a.line.styles[35]=b.line.styles[35]=17;if(mutation==3)a.line.numCharsInLine=b.line.numCharsInLine=34;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;PortLayout::threadsTrace=&a.trace;OriginalLayout::threadsTrace=&b.trace;try{a.view.LayoutLine(a.model,&a.surface,a.style,&a.line,40,false);}catch(const std::runtime_error&){ae=true;}try{b.view.LayoutLine(b.model,&b.surface,b.style,&b.line,40,false);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b)){std::fprintf(stderr,"layout stale/failure %d/%d\n",mutation,fail);return false;}}return true;}
}
extern "C" bool notex_compare_edit_view_layout_reference(){if(!Policies()||!WorkerAndDestructorPolicy()||!StaleAndFailures())return false;std::puts("PASS original EditView LayoutLine validation, casing, segments, worker policy, wrapping, destructor mutation and exceptions");return true;}

