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
#include "ScintillaMessages.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_caret_ffi.h"
namespace NotexEditorCaretReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(SelectionPosition p):caret(p),anchor(p){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}};
struct Limits{SelectionPosition start,end;};
struct Model;
struct Ranges{Model *owner;std::array<SelectionRange,3> ranges;SelectionRange rectangular;size_t count=3,main=1;Selection::SelTypes selType=Selection::SelTypes::stream;bool extends=false;bool MoveExtends()const{return extends;}bool IsRectangular()const{return selType==Selection::SelTypes::rectangle||selType==Selection::SelTypes::thin;}SelectionRange &Range(size_t r){return ranges[r];}SelectionRange &RangeMain(){return ranges[main];}SelectionRange &Rectangular(){return rectangular;}size_t Count()const{return count;}size_t Main()const{return main;}Sci::Position MainCaret(){return RangeMain().caret.Position();}NotexEditorCaretReference::Limits Limits()const;void SetSelection(SelectionRange);void DropAdditionalRanges();void RemoveDuplicates();};
struct Document{bool IsLineEndPosition(Sci::Position p)const{return p%10==9;}bool IsLineStartPosition(Sci::Position p)const{return p%10==0;}Sci::Position LineStartPosition(Sci::Position p)const{return p/10*10;}Sci::Position VCHomePosition(Sci::Position p)const{return p/10*10+3;}Sci::Position LineEndPosition(Sci::Position p)const{return p/10*10+9;}};
struct Event{int op;Sci::Position a,b,vs;int type;size_t count,main;Sci::Position caret,anchor;bool operator==(const Event &v)const{return std::tie(op,a,b,vs,type,count,main,caret,anchor)==std::tie(v.op,v.a,v.b,v.vs,v.type,v.count,v.main,v.caret,v.anchor);}};
struct Model{
 Document document,*pdoc=&document;Ranges sel{this};VirtualSpace virtualSpaceOptions=VirtualSpace::None;bool multipleSelection=true,additionalSelectionTyping=true;int lastXChosen=37,caretPolicies=3,throwAt=-1,mutate=0;std::vector<Event>events;
 void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position vs=0){events.push_back({op,a,b,vs,static_cast<int>(sel.selType),sel.count,sel.main,sel.RangeMain().caret.Position(),sel.RangeMain().anchor.Position()});if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected caret action");if(op==6&&mutate){sel.count=1+mutate;sel.main=0;sel.selType=static_cast<Selection::SelTypes>((static_cast<int>(sel.selType)+mutate)%5);additionalSelectionTyping=!additionalSelectionTyping;}}
 void InvalidateWholeSelection(){Hit(6);}
 SelectionPosition MovePositionSoVisible(SelectionPosition p,int direction){Hit(16,p.Position(),direction,p.VirtualSpace());return SelectionPosition(std::clamp<Sci::Position>(p.Position(),0,200),p.VirtualSpace());}
 void SetRectangularRange(){Hit(19);}
 SelectionRange SelectionMove(Message message,size_t r){Hit(23,static_cast<int>(message),r);const auto &range=sel.Range(r);return SelectionRange(SelectionPosition(range.caret.Position()+static_cast<int>(message)%3-1,range.caret.VirtualSpace()),range.anchor);}
 void MovedCaret(SelectionPosition p,SelectionPosition old,bool,int){Hit(26,p.Position(),old.Position(),p.VirtualSpace()*10+old.VirtualSpace());}
 void SetLastXChosen(){Hit(27);}
 SelectionPosition PositionUpOrDown(SelectionPosition p,int direction,int lastX){Hit(28,p.Position(),direction,lastX);return SelectionPosition(std::clamp<Sci::Position>(p.Position()+direction*10,0,200),p.VirtualSpace());}
 void SetSelection(SelectionPosition p,SelectionPosition anchor){Hit(31,p.Position(),anchor.Position());sel.ranges[sel.main]=SelectionRange(p,anchor);}
};
NotexEditorCaretReference::Limits Ranges::Limits()const{SelectionPosition start=ranges[0].caret,end=start;for(size_t r=0;r<count;++r){for(auto p:{ranges[r].caret,ranges[r].anchor}){if(p<start)start=p;if(end<p)end=p;}}return {start,end};}
void Ranges::SetSelection(SelectionRange range){owner->Hit(5,range.caret.Position(),range.anchor.Position());ranges[0]=range;main=0;count=1;}
void Ranges::DropAdditionalRanges(){owner->Hit(7);ranges[0]=ranges[main];main=0;count=1;}
void Ranges::RemoveDuplicates(){owner->Hit(25);}
struct OriginalEditor:Model{int HorizontalMove(Message);void CursorUpOrDown(int,Selection::SelTypes);};
struct OwnedEditor:Model{int HorizontalMove(Message);void CursorUpOrDown(int,Selection::SelTypes);};
#include "notex_reference_editor_with_extends.inc"
#include "notex_reference_editor_natural_direction.inc"
#include "notex_reference_editor_rect_extend.inc"
#define Editor OriginalEditor
#include "notex_reference_editor_horizontal_move.inc"
#include "notex_reference_editor_cursor_up_down.inc"
#undef Editor
#define Editor OwnedEditor
int Editor::HorizontalMove(Message iMessage){
#include "notex_editor_horizontal_move_body.inc"
}
void Editor::CursorUpOrDown(int direction,Selection::SelTypes selt){
#include "notex_editor_cursor_up_down_body.inc"
}
#undef Editor
bool Same(const Model&a,const Model&b){bool ranges=true;for(size_t r=0;r<3;++r)ranges&=a.sel.ranges[r].caret==b.sel.ranges[r].caret&&a.sel.ranges[r].anchor==b.sel.ranges[r].anchor;return ranges&&a.sel.rectangular.caret==b.sel.rectangular.caret&&a.sel.rectangular.anchor==b.sel.rectangular.anchor&&a.sel.selType==b.sel.selType&&a.sel.main==b.sel.main&&a.sel.count==b.sel.count&&a.events==b.events;}
void Initialise(Model &model,int seed,int throwAt){model.sel.count=1+seed%3;model.sel.main=seed%model.sel.count;model.sel.selType=static_cast<Selection::SelTypes>(seed%5);model.sel.extends=seed%2;model.multipleSelection=seed%3!=0;model.additionalSelectionTyping=seed%2;model.virtualSpaceOptions=static_cast<VirtualSpace>(seed%8);model.mutate=seed%3;model.throwAt=throwAt;for(size_t r=0;r<3;++r)model.sel.ranges[r]=SelectionRange(SelectionPosition(seed*7%201,seed%3),SelectionPosition(seed*11%201,(seed/2)%3));model.sel.rectangular=SelectionRange(SelectionPosition(seed*13%201,seed%3),SelectionPosition(seed*17%201,(seed/3)%3));}
bool Compare(){size_t cases=0;
 for(int kind:{0,1})for(int argument=kind? -1:2000;argument<=(kind?1:3000);++argument)for(int seed=0;seed<60;++seed)for(int throwAt:{-1,1,2,3,4,5,6})for(int selection=0;selection<(kind?5:1);++selection){
  if(kind&&argument==0)continue;
  OriginalEditor a;
  OwnedEditor b;
  Initialise(a,seed,throwAt);
  Initialise(b,seed,throwAt);
  bool failA=false,failB=false;
  try{if(kind)a.CursorUpOrDown(argument,static_cast<Selection::SelTypes>(selection));else a.HorizontalMove(static_cast<Message>(argument));}catch(...){failA=true;}
  try{if(kind)b.CursorUpOrDown(argument,static_cast<Selection::SelTypes>(selection));else b.HorizontalMove(static_cast<Message>(argument));}catch(...){failB=true;}
  if(failA!=failB||!Same(a,b)){std::fprintf(stderr,"caret mismatch kind=%d command=%d seed=%d throw=%d selection=%d failures=%d/%d events=%zu/%zu\n",kind,argument,seed,throwAt,selection,failA,failB,a.events.size(),b.events.size());return false;}++cases;
 }
 std::printf("PASS editor multiple/rectangular caret: %zu horizontal/vertical/state/reentrant/throw cases\n",cases);return true;
}
}
extern "C" bool notex_compare_editor_caret_reference(){return NotexEditorCaretReference::Compare();}
