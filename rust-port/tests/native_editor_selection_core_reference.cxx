#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_selection_core_ffi.h"
namespace NotexEditorSelectionCoreReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
enum class WorkItems{updateUI};
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(SelectionPosition p):caret(p),anchor(p){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}SelectionPosition Start()const{return anchor<caret?anchor:caret;}SelectionPosition End()const{return caret<anchor?anchor:caret;}bool operator==(const SelectionRange&r)const{return caret==r.caret&&anchor==r.anchor;}};
struct Model;
struct Ranges{Model*owner;std::array<SelectionRange,3> ranges;SelectionRange rectangular;size_t count=3,main=1;Selection::SelTypes selType=Selection::SelTypes::stream;bool extends=false;size_t Count()const{return count;}SelectionRange&Range(size_t r){return ranges[r];}SelectionRange&RangeMain(){return ranges[main];}SelectionRange&Rectangular(){return rectangular;}bool IsRectangular()const{return selType==Selection::SelTypes::rectangle||selType==Selection::SelTypes::thin;}bool MoveExtends()const{return extends;}Sci::Position MainCaret(){return RangeMain().caret.Position();}bool Empty()const{for(size_t r=0;r<count;++r)if(ranges[r].caret!=ranges[r].anchor)return false;return true;}SelectionPosition Last()const{return ranges[count-1].End();}void Clear();void DropAdditionalRanges();};
struct Document{Sci::Line SciLineFromPosition(Sci::Position p)const{return p/10;}};
struct Event{int op;Sci::Position a,b,vs;int type;size_t count,main;Sci::Position caret,anchor;bool operator==(const Event&v)const{return std::tie(op,a,b,vs,type,count,main,caret,anchor)==std::tie(v.op,v.a,v.b,v.vs,v.type,v.count,v.main,v.caret,v.anchor);}};
struct Model{
 Document document,*pdoc=&document;Ranges sel{this};struct Margin{struct Highlight{bool NeedsDrawing(Sci::Line line)const{return line%2==0;}}highlightDelimiter;}marginView;
 bool multipleSelection=true;int caretPolicies=3,throwAt=-1,mutate=0;std::vector<Event>events;
 void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position vs=0){events.push_back({op,a,b,vs,static_cast<int>(sel.selType),sel.count,sel.main,sel.RangeMain().caret.Position(),sel.RangeMain().anchor.Position()});if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected selection action");if(mutate&&(op==9||op==10||op==20)){sel.count=1+mutate;sel.main=0;sel.selType=static_cast<Selection::SelTypes>((static_cast<int>(sel.selType)+mutate)%5);sel.RangeMain().anchor=SelectionPosition((sel.RangeMain().anchor.Position()+mutate)%100,mutate);}}
 SelectionPosition ClampPositionIntoDocument(SelectionPosition p){Hit(0,p.Position(),0,p.VirtualSpace());if(p.Position()<0||p.Position()>100)p.SetPosition(std::clamp<Sci::Position>(p.Position(),0,100));return p;}
 SelectionRange LineSelectionRange(SelectionPosition p,SelectionPosition a)const{if(a<p)return SelectionRange(SelectionPosition(p.Position()/10*10+9),SelectionPosition(a.Position()/10*10));return SelectionRange(SelectionPosition(p.Position()/10*10),SelectionPosition(a.Position()/10*10+9));}
 void SetRectangularRange(){Hit(9);}
 void ClaimSelection(){Hit(10);}
 void SetHoverIndicatorPosition(Sci::Position p){Hit(12,p);}
 void RedrawSelMargin(){Hit(14);}
 void QueueIdleWork(WorkItems){Hit(15);}
 void ContainerNeedsUpdate(Update){Hit(20);}
 void InvalidateRange(Sci::Position a,Sci::Position b){Hit(21,a,b);}
 SelectionPosition MovePositionOutsideChar(SelectionPosition p,Sci::Position delta){Hit(25,p.Position(),delta,p.VirtualSpace());if(p.Position()%7==0)p.SetPosition(std::clamp<Sci::Position>(p.Position()+(delta<0?-1:1),0,100));return p;}
 void MovedCaret(SelectionPosition p,SelectionPosition old,bool ensure,int policies){Hit(32,p.Position(),old.Position(),p.VirtualSpace()*100+old.VirtualSpace()*10+ensure+policies);}
};
void Ranges::Clear(){owner->Hit(19);count=1;main=0;selType=Selection::SelTypes::stream;ranges[0]=SelectionRange(SelectionPosition(0));}
void Ranges::DropAdditionalRanges(){owner->Hit(27);ranges[0]=ranges[main];count=1;main=0;}
#define DECLARE_METHODS void SetSelection(SelectionPosition,SelectionPosition);void SetSelection(SelectionPosition);void SetEmptySelection(SelectionPosition);void InvalidateSelection(SelectionRange,bool=false);void MovePositionTo(SelectionPosition,Selection::SelTypes,bool);
struct OriginalEditor:Model{DECLARE_METHODS};struct OwnedEditor:Model{DECLARE_METHODS};
#undef DECLARE_METHODS
#define Editor OriginalEditor
#include "notex_reference_editor_set_selection_both.inc"
#include "notex_reference_editor_set_selection_caret.inc"
#include "notex_reference_editor_set_empty_selection.inc"
#include "notex_reference_editor_invalidate_selection.inc"
#include "notex_reference_editor_move_position_to.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::SetSelection(SelectionPosition currentPos_,SelectionPosition anchor_){
#include "notex_editor_set_selection_both_body.inc"
}
void Editor::SetSelection(SelectionPosition currentPos_){
#include "notex_editor_set_selection_caret_body.inc"
}
void Editor::SetEmptySelection(SelectionPosition currentPos_){
#include "notex_editor_set_empty_selection_body.inc"
}
void Editor::InvalidateSelection(SelectionRange newMain,bool invalidateWholeSelection){
#include "notex_editor_invalidate_selection_body.inc"
}
void Editor::MovePositionTo(SelectionPosition newPos,Selection::SelTypes selt,bool ensureVisible){
#include "notex_editor_move_position_to_body.inc"
}
#undef Editor
bool Same(const Model&a,const Model&b){bool ranges=true;for(size_t r=0;r<3;++r)ranges&=a.sel.ranges[r]==b.sel.ranges[r];return ranges&&a.sel.rectangular==b.sel.rectangular&&a.sel.selType==b.sel.selType&&a.sel.main==b.sel.main&&a.sel.count==b.sel.count&&a.events==b.events;}
void Initialise(Model&model,int seed,int throwAt){model.sel.count=1+seed%3;model.sel.main=seed%model.sel.count;model.sel.selType=static_cast<Selection::SelTypes>(seed%5);model.sel.extends=seed%2;model.multipleSelection=seed%3!=0;model.mutate=seed%3;model.throwAt=throwAt;for(size_t r=0;r<3;++r)model.sel.ranges[r]=SelectionRange(SelectionPosition(seed*7%101,seed%3),SelectionPosition(seed*11%101,(seed/2)%3));if(seed%4==0)model.sel.ranges[model.sel.main].anchor=model.sel.ranges[model.sel.main].caret;model.sel.rectangular=SelectionRange(SelectionPosition(seed*13%101,seed%3),SelectionPosition(seed*17%101,(seed/3)%3));}
template<class T>void Run(T&editor,int kind,int argument,int selection,bool flag){SelectionPosition caret(argument,2),anchor(61,3);switch(kind){case 0:editor.SetSelection(caret,anchor);break;case 1:editor.SetSelection(caret);break;case 2:editor.SetEmptySelection(caret);break;case 3:editor.InvalidateSelection(SelectionRange(caret,anchor),flag);break;case 4:editor.MovePositionTo(caret,static_cast<Selection::SelTypes>(selection),flag);break;}}
bool Compare(){size_t cases=0;for(int kind=0;kind<5;++kind)for(int seed=0;seed<60;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8})for(int argument:{-2,0,7,21,100,102})for(int selection=0;selection<(kind==4?5:1);++selection)for(bool flag:{false,true}){
 OriginalEditor a;OwnedEditor b;Initialise(a,seed,throwAt);Initialise(b,seed,throwAt);bool failA=false,failB=false;
 try{Run(a,kind,argument,selection,flag);}catch(...){failA=true;}try{Run(b,kind,argument,selection,flag);}catch(...){failB=true;}
 if(failA!=failB||!Same(a,b)){std::fprintf(stderr,"selection core mismatch kind=%d seed=%d throw=%d arg=%d selection=%d flag=%d failures=%d/%d events=%zu/%zu\n",kind,seed,throwAt,argument,selection,flag,failA,failB,a.events.size(),b.events.size());for(const auto&e:a.events)std::fprintf(stderr," A %d %lld %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b),static_cast<long long>(e.vs));for(const auto&e:b.events)std::fprintf(stderr," B %d %lld %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b),static_cast<long long>(e.vs));return false;}++cases;
 }std::printf("PASS editor selection core: %zu selection/clamping/invalidation/transition/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_selection_core_reference(){return NotexEditorSelectionCoreReference::Compare();}
