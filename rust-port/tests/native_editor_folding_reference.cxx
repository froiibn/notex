#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "notex_editor_folding_ffi.h"
namespace NotexEditorFoldingReference{
using namespace Scintilla;
struct Model;struct Document{Model*owner;std::vector<FoldLevel>levels;Sci::Line GetLastChild(Sci::Line,std::optional<FoldLevel> = {});FoldLevel GetFoldLevel(Sci::Line);Sci::Line GetFoldParent(Sci::Line);Sci::Line LinesTotal();Sci::Line SciLineFromPosition(Sci::Position);Sci::Position Length();void EnsureStyledTo(Sci::Position);};
struct Contraction{Model*owner;std::vector<bool>expanded,visible;bool SetVisible(Sci::Line,Sci::Line,bool);bool GetExpanded(Sci::Line);bool SetExpanded(Sci::Line,bool);bool GetVisible(Sci::Line);Sci::Line ContractedNext(Sci::Line);Sci::Line HiddenLines();void ExpandAll();};
struct Model{int seed=0,throwAt=-1;Document document{this},*pdoc=&document;Contraction contraction{this},*pcs=&contraction;struct{Sci::Position caret=0;Sci::Position MainCaret(){return caret;}}sel;AutomaticFold foldAutomatic=AutomaticFold::None;bool inHook=false,didHook=false;std::function<void()>lexHook;std::vector<std::tuple<int,Sci::Position,Sci::Position,Sci::Position>>events;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position c=0){events.emplace_back(op,a,b,c);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected folding callback failure");}
void Lex(){if(lexHook&&!inHook&&!didHook){didHook=true;struct Guard{bool&active;Guard(bool&v):active(v){active=true;}~Guard(){active=false;}}guard(inHook);lexHook();}}
void RedrawSelMargin(){Hit(10);if(seed%11==0&&pcs->expanded.size()>1)pcs->expanded[1]=!pcs->expanded[1];}
void EnsureCaretVisible(){Hit(11);sel.caret=std::max<Sci::Position>(0,sel.caret);}
void EnsureLineVisible(Sci::Line line,bool enforce){Hit(13,line,enforce);if(line>=0&&line<static_cast<Sci::Line>(pcs->visible.size()))pcs->visible[line]=true;}
void GoToLine(Sci::Line line){Hit(14,line);sel.caret=line*10;}
void SetScrollBars(){Hit(15);if(seed%5==0)sel.caret=0;}
void Redraw(){Hit(16);}
void NotifyNeedShown(Sci::Position pos,Sci::Position length){Hit(23,pos,length);}
};
Sci::Line Document::GetLastChild(Sci::Line line,std::optional<FoldLevel>level){owner->Hit(level?1:0,line,level?static_cast<int>(*level):-1);owner->Lex();if(line<0||line>=static_cast<Sci::Line>(levels.size()))return line;const int target=LevelNumber(level?*level:levels[line]);Sci::Line end=line+1;while(end<static_cast<Sci::Line>(levels.size())&&LevelNumber(levels[end])>target)++end;return end-1;}
FoldLevel Document::GetFoldLevel(Sci::Line line){owner->Hit(2,line);return line>=0&&line<static_cast<Sci::Line>(levels.size())?levels[line]:FoldLevel::Base;}
Sci::Line Document::GetFoldParent(Sci::Line line){owner->Hit(7,line);if(line<=0)return-1;const int target=line<static_cast<Sci::Line>(levels.size())?LevelNumber(levels[line]):static_cast<int>(FoldLevel::Base);for(Sci::Line parent=std::min<Sci::Line>(line-1,levels.size()-1);parent>=0;--parent)if(LevelNumber(levels[parent])<target)return parent;return-1;}
Sci::Line Document::LinesTotal(){owner->Hit(8);return levels.size();}
Sci::Line Document::SciLineFromPosition(Sci::Position position){owner->Hit(22,position);return std::clamp<Sci::Line>(position/10,0,levels.size()-1);}
Sci::Position Document::Length(){owner->Hit(19);return levels.size()*10;}
void Document::EnsureStyledTo(Sci::Position position){owner->Hit(18,position);owner->Lex();}
bool Contraction::SetVisible(Sci::Line first,Sci::Line last,bool value){owner->Hit(3,first,last,value);bool changed=false;for(Sci::Line line=std::max<Sci::Line>(0,first);line<=last&&line<static_cast<Sci::Line>(visible.size());++line){changed|=visible[line]!=value;visible[line]=value;}if(owner->seed%7==0)owner->sel.caret=std::max<Sci::Line>(0,first)*10;return changed;}
bool Contraction::GetExpanded(Sci::Line line){owner->Hit(4,line);return line>=0&&line<static_cast<Sci::Line>(expanded.size())?expanded[line]:owner->seed%2==0;}
bool Contraction::SetExpanded(Sci::Line line,bool value){owner->Hit(5,line,value);if(line<0||line>=static_cast<Sci::Line>(expanded.size()))return false;const bool changed=expanded[line]!=value;expanded[line]=value;return changed;}
bool Contraction::GetVisible(Sci::Line line){owner->Hit(6,line);return line>=0&&line<static_cast<Sci::Line>(visible.size())?visible[line]:owner->seed%2==0;}
Sci::Line Contraction::ContractedNext(Sci::Line start){owner->Hit(9,start);for(Sci::Line line=std::max<Sci::Line>(0,start);line<static_cast<Sci::Line>(expanded.size());++line)if(!expanded[line])return line;return-1;}
Sci::Line Contraction::HiddenLines(){owner->Hit(17);return std::count(visible.begin(),visible.end(),false);}
void Contraction::ExpandAll(){owner->Hit(20);std::fill(expanded.begin(),expanded.end(),true);}
struct OriginalEditor:Model{Sci::Line ExpandLine(Sci::Line);void SetFoldExpanded(Sci::Line,bool);void FoldLine(Sci::Line,FoldAction);void FoldExpand(Sci::Line,FoldAction,FoldLevel);Sci::Line ContractedFoldNext(Sci::Line)const noexcept;void FoldAll(FoldAction);void FoldChanged(Sci::Line,FoldLevel,FoldLevel);void NeedShown(Sci::Position,Sci::Position);};
struct OwnedEditor:Model{Sci::Line ExpandLine(Sci::Line);void SetFoldExpanded(Sci::Line,bool);void FoldLine(Sci::Line,FoldAction);void FoldExpand(Sci::Line,FoldAction,FoldLevel);Sci::Line ContractedFoldNext(Sci::Line)const noexcept;void FoldAll(FoldAction);void FoldChanged(Sci::Line,FoldLevel,FoldLevel);void NeedShown(Sci::Position,Sci::Position);};
#define Editor OriginalEditor
#include "notex_reference_editor_folding_expand.inc"
#include "notex_reference_editor_folding_set.inc"
#include "notex_reference_editor_folding_line.inc"
#include "notex_reference_editor_folding_children.inc"
#include "notex_reference_editor_folding_contracted.inc"
#include "notex_reference_editor_folding_all.inc"
#include "notex_reference_editor_folding_changed.inc"
#include "notex_reference_editor_folding_need.inc"
#undef Editor
#define Editor OwnedEditor
Sci::Line Editor::ExpandLine(Sci::Line line){
#include "notex_editor_folding_expand_body.inc"
}
void Editor::SetFoldExpanded(Sci::Line lineDoc,bool expanded){
#include "notex_editor_folding_set_body.inc"
}
void Editor::FoldLine(Sci::Line line,FoldAction action){
#include "notex_editor_folding_line_body.inc"
}
void Editor::FoldExpand(Sci::Line line,FoldAction action,FoldLevel level){
#include "notex_editor_folding_children_body.inc"
}
Sci::Line Editor::ContractedFoldNext(Sci::Line lineStart)const noexcept{
#include "notex_editor_folding_contracted_body.inc"
}
void Editor::FoldAll(FoldAction action){
#include "notex_editor_folding_all_body.inc"
}
void Editor::FoldChanged(Sci::Line line,FoldLevel levelNow,FoldLevel levelPrev){
#include "notex_editor_folding_changed_body.inc"
}
void Editor::NeedShown(Sci::Position pos,Sci::Position len){
#include "notex_editor_folding_need_body.inc"
}
#undef Editor
void Initialize(Model&m,int seed,int fail,size_t lines){m.seed=seed;m.throwAt=fail;constexpr int depth[]={0,1,2,1,2,0,1,0};for(size_t line=0;line<lines;++line){const int d=depth[(line+seed)%8],next=depth[(line+seed+1)%8];const bool header=(line+1<lines&&next>d)||line%11==0;m.document.levels.push_back(static_cast<FoldLevel>(0x400+d+(header?0x2000:0)+(line%13==0?0x1000:0)));m.contraction.expanded.push_back((line+seed)%3!=0);m.contraction.visible.push_back(seed%7==0||(line+seed)%5!=0);}m.sel.caret=(seed%lines)*10+3;m.foldAutomatic=static_cast<AutomaticFold>(seed%8);}
bool Same(const Model&a,const Model&b){return a.events==b.events&&a.document.levels==b.document.levels&&a.contraction.expanded==b.contraction.expanded&&a.contraction.visible==b.contraction.visible&&a.sel.caret==b.sel.caret&&a.didHook==b.didHook&&a.inHook==b.inHook;}
bool Compare(){size_t cases=0;for(int seed=0;seed<96;++seed)for(int kind=0;kind<8;++kind)for(int action:{-1,0,1,2,4,5,6})for(int fail=-1;fail<18;++fail){if(kind==4&&fail!=-1)continue;OriginalEditor a;OwnedEditor b;const size_t count=6+seed%19;Initialize(a,seed,fail,count);Initialize(b,seed,fail,count);const Sci::Line line=seed%(count+2)-1;const auto now=static_cast<FoldLevel>(0x400+(seed*3)%6+(seed%4==0?0x2000:0)+(seed%7==0?0x1000:0)),previous=static_cast<FoldLevel>(0x400+(seed*5)%6+(seed%3==0?0x2000:0)+(seed%11==0?0x1000:0));if(kind==6&&line>=0&&line<static_cast<Sci::Line>(count))a.document.levels[line]=b.document.levels[line]=now;if(seed%13==0){a.lexHook=[&](){a.FoldChanged(1,static_cast<FoldLevel>(0x2401),FoldLevel::Base);a.document.levels.push_back(FoldLevel::Base);a.contraction.expanded.push_back(true);a.contraction.visible.push_back(true);};b.lexHook=[&](){b.FoldChanged(1,static_cast<FoldLevel>(0x2401),FoldLevel::Base);b.document.levels.push_back(FoldLevel::Base);b.contraction.expanded.push_back(true);b.contraction.visible.push_back(true);};}
auto run=[&](auto&e){switch(kind){case 0:return e.ExpandLine(line);case 1:e.SetFoldExpanded(line,action!=0);return Sci::Line{0};case 2:e.FoldLine(line,static_cast<FoldAction>(action));return Sci::Line{0};case 3:e.FoldExpand(line,static_cast<FoldAction>(action),previous);return Sci::Line{0};case 4:return e.ContractedFoldNext(line);case 5:e.FoldAll(static_cast<FoldAction>(action));return Sci::Line{0};case 6:e.FoldChanged(line,now,previous);return Sci::Line{0};default:e.NeedShown(line*10+3,seed%35-5);return Sci::Line{0};}};Sci::Line pa=-99,pb=-99;bool fa=false,fb=false;try{pa=run(a);}catch(...){fa=true;}try{pb=run(b);}catch(...){fb=true;}if(fa!=fb||pa!=pb||!Same(a,b)){std::fprintf(stderr,"editor folding mismatch seed=%d kind=%d action=%d throw=%d line=%lld failures=%d/%d result=%lld/%lld events=%zu/%zu\n",seed,kind,action,fail,static_cast<long long>(line),fa,fb,static_cast<long long>(pa),static_cast<long long>(pb),a.events.size(),b.events.size());for(const auto&[op,x,y,z]:a.events)std::fprintf(stderr," A %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));for(const auto&[op,x,y,z]:b.events)std::fprintf(stderr," B %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));return false;}++cases;}
OriginalEditor deepA;OwnedEditor deepB;Initialize(deepA,1,-1,512);Initialize(deepB,1,-1,512);for(Model*m:{static_cast<Model*>(&deepA),static_cast<Model*>(&deepB)})for(size_t line=0;line<512;++line){m->document.levels[line]=static_cast<FoldLevel>(0x400+line+(line<511?0x2000:0));m->contraction.expanded[line]=true;}if(deepA.ExpandLine(0)!=deepB.ExpandLine(0)||!Same(deepA,deepB))return false;++cases;
std::printf("PASS editor folding: %zu expand/contract/toggle/all/changed/automatic/512-depth/lex-reentry/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_folding_reference(){return NotexEditorFoldingReference::Compare();}
