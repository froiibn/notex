#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
extern "C" bool notex_editor_ensure_visible(void*,bool(*)(void*,unsigned,intptr_t,intptr_t,intptr_t*)noexcept,intptr_t,bool)noexcept;
namespace NotexEnsureVisibleReference {
using namespace Scintilla;
struct Model;
struct Document{Model*owner;FoldLevel GetFoldLevel(Sci::Line);Sci::Line GetFoldParent(Sci::Line);};
struct Contraction{Model*owner;bool GetVisible(Sci::Line);bool GetExpanded(Sci::Line);void SetExpanded(Sci::Line,bool);Sci::Line DisplayFromDoc(Sci::Line);};
enum class WrapScope{wsAll};
struct Model{
 int seed=0,fail=-1,calls=0;bool mutate=false;Document document{this},*pdoc=&document;Contraction contraction{this},*pcs=&contraction;
 struct{Sci::Line start=0;}wrapPending;struct{VisiblePolicy policy{};int slop=0;}visiblePolicy;Sci::Line topLine=0;bool expanded[16]{},visible[16]{};std::vector<std::tuple<int,Sci::Line,Sci::Line>>trace;
 void Hit(int op,Sci::Line a=0,Sci::Line b=0){trace.emplace_back(op,a,b);if(calls++==fail)throw std::runtime_error("visibility callback failure");}
 bool WrapLines(WrapScope){Hit(1);if(mutate){visiblePolicy.slop=(visiblePolicy.slop+1)%11;topLine=(topLine+3)%29;}return seed%3==0;}
 void Redraw(){Hit(3);if(mutate)visiblePolicy.policy=static_cast<VisiblePolicy>((int(visiblePolicy.policy)+1)&7);}
 Sci::Line ExpandLine(Sci::Line line){Hit(9,line);for(Sci::Line i=line;i<std::min<Sci::Line>(16,line+4);++i)if(i>=0)visible[i]=true;return line+3;}
 void SetScrollBars(){Hit(10);if(mutate)topLine=(topLine+2)%29;}
 Sci::Line LinesOnScreen(){Hit(16);if(mutate)topLine=(topLine+1)%29;return seed%17+1;}
 Sci::Line MaxScrollPos(){Hit(17);if(mutate){visiblePolicy.slop=(visiblePolicy.slop+2)%11;topLine=(topLine+4)%29;}return seed%31;}
 void SetTopLine(Sci::Line line){Hit(18,line);topLine=line;}
 void SetVerticalScrollPos(){Hit(19);}
};
FoldLevel Document::GetFoldLevel(Sci::Line line){owner->Hit(5,line);return static_cast<FoldLevel>(0x400+((line%3)==0?0x1000:0));}
Sci::Line Document::GetFoldParent(Sci::Line line){owner->Hit(6,line);return line>0?(line-1)/4:-1;}
bool Contraction::GetVisible(Sci::Line line){owner->Hit(4,line);return line<0||line>=16||owner->visible[line];}
bool Contraction::GetExpanded(Sci::Line line){owner->Hit(7,line);return line<0||line>=16||owner->expanded[line];}
void Contraction::SetExpanded(Sci::Line line,bool value){owner->Hit(8,line,value);if(line>=0&&line<16)owner->expanded[line]=value;}
Sci::Line Contraction::DisplayFromDoc(Sci::Line line){owner->Hit(12,line);if(owner->mutate)owner->topLine=(owner->topLine+1)%29;return line*2+owner->seed%3;}
namespace Original{struct Editor:Model{void EnsureLineVisible(Sci::Line,bool);};
#include "notex_reference_editor_ensure_visible.inc"
}
namespace Port{struct Editor:Model{void EnsureLineVisible(Sci::Line,bool);};
#include "notex_editor_ensure_visible_method.inc"
}
template<class E>void Init(E&e,int seed,bool mutation,int fail){e.seed=seed;e.mutate=mutation;e.fail=fail;e.topLine=seed%29;e.wrapPending.start=seed%19-3;e.visiblePolicy.policy=static_cast<VisiblePolicy>(seed%8);e.visiblePolicy.slop=seed%11-3;for(int i=0;i<16;++i){e.visible[i]=(seed+i)%3==0;e.expanded[i]=(seed+i)%4==0;}}
bool Compare(){size_t count=0;for(int seed=0;seed<384;++seed)for(Sci::Line line:{-1,0,1,3,4,7,10,15,17})for(bool enforce:{false,true})for(bool mutate:{false,true})for(int fail:{-1,0,2,4,8,15,23,35}){
 Original::Editor a;Port::Editor b;Init(a,seed,mutate,fail);Init(b,seed,mutate,fail);bool ae=false,be=false;try{a.EnsureLineVisible(line,enforce);}catch(...){ae=true;}try{b.EnsureLineVisible(line,enforce);}catch(...){be=true;}++count;
 if(ae!=be||a.trace!=b.trace||a.topLine!=b.topLine||a.visiblePolicy.policy!=b.visiblePolicy.policy||a.visiblePolicy.slop!=b.visiblePolicy.slop||!std::equal(a.visible,a.visible+16,b.visible)||!std::equal(a.expanded,a.expanded+16,b.expanded)){std::fprintf(stderr,"Ensure visible seed=%d line=%lld enforce=%d mutate=%d fail=%d traces=%zu/%zu top=%lld/%lld\n",seed,static_cast<long long>(line),enforce,mutate,fail,a.trace.size(),b.trace.size(),static_cast<long long>(a.topLine),static_cast<long long>(b.topLine));return false;}}
 std::printf("PASS EnsureLineVisible %zu original recursion/fold/wrap/scroll/reentry/failure traces\n",count);return true;}
}
extern "C" bool notex_compare_editor_ensure_visible_reference(){return NotexEnsureVisibleReference::Compare();}
