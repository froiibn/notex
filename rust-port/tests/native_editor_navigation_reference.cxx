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
#include "notex_editor_navigation_ffi.h"
namespace NotexEditorNavigationReference{
using namespace Scintilla;using SelectionPosition=Scintilla::Internal::SelectionPosition;
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(SelectionPosition p):caret(p),anchor(p){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}bool Empty()const{return caret==anchor;}SelectionPosition Start()const{return anchor<caret?anchor:caret;}SelectionPosition End()const{return caret<anchor?anchor:caret;}};
struct Model;
struct Document{Model *owner;bool IsLineStartPosition(Sci::Position);bool IsLineEndPosition(Sci::Position);Sci::Position NextWordStart(Sci::Position,int);Sci::Position NextWordEnd(Sci::Position,int);Sci::Position WordPartLeft(Sci::Position);Sci::Position WordPartRight(Sci::Position);Sci::Position LineStartPosition(Sci::Position);Sci::Position VCHomePosition(Sci::Position);Sci::Position LineEndPosition(Sci::Position);};
struct Ranges{Model *owner;std::array<SelectionRange,3> ranges;SelectionRange &Range(size_t r){return ranges[r];}void TrimOtherSelections(size_t,const SelectionRange &);};
struct Event{int op;Sci::Position a,b;Sci::Position caret,anchor,virtualSpace;bool operator==(const Event &v)const{return std::tie(op,a,b,caret,anchor,virtualSpace)==std::tie(v.op,v.a,v.b,v.caret,v.anchor,v.virtualSpace);}};
struct Model{
 Document document{this},*pdoc=&document;Ranges sel{this,{}};VirtualSpace virtualSpaceOptions=VirtualSpace::None;
 int throwAt=-1,mutate=0;std::vector<Event> events;
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,sel.ranges[0].caret.Position(),sel.ranges[0].anchor.Position(),sel.ranges[0].caret.VirtualSpace()});if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected navigation callback");if(op==16&&mutate){sel.ranges[0]=SelectionRange(SelectionPosition(9,1),SelectionPosition(2,2));}}
 SelectionPosition MovePositionSoVisible(SelectionPosition p,int direction){Hit(16,p.Position(),direction);return SelectionPosition(std::clamp<Sci::Position>(p.Position(),0,100),p.VirtualSpace());}
 Sci::Position StartEndDisplayLine(Sci::Position p,bool start){Hit(8,p,start);return p/5*5+(start?0:4);}
 Sci::Position HomeWrapPosition(Sci::Position p){Hit(9,p);return p/5*5;}
 Sci::Position VCHomeDisplayPosition(Sci::Position p){Hit(11,p);return p/5*5+1;}
 Sci::Position VCHomeWrapPosition(Sci::Position p){Hit(12,p);return p/5*5+2;}
 Sci::Position LineEndWrapPosition(Sci::Position p){Hit(14,p);return p/5*5+3;}
};
bool Document::IsLineStartPosition(Sci::Position p){owner->Hit(1,p);return p%10==0;}
bool Document::IsLineEndPosition(Sci::Position p){owner->Hit(2,p);return p%10==9;}
Sci::Position Document::NextWordStart(Sci::Position p,int d){owner->Hit(3,p,d);return p+d*4;}
Sci::Position Document::NextWordEnd(Sci::Position p,int d){owner->Hit(4,p,d);return p+d*5;}
Sci::Position Document::WordPartLeft(Sci::Position p){owner->Hit(5,p);return p-2;}
Sci::Position Document::WordPartRight(Sci::Position p){owner->Hit(6,p);return p+2;}
Sci::Position Document::LineStartPosition(Sci::Position p){owner->Hit(7,p);return p/10*10;}
Sci::Position Document::VCHomePosition(Sci::Position p){owner->Hit(10,p);return p/10*10+3;}
Sci::Position Document::LineEndPosition(Sci::Position p){owner->Hit(13,p);return p/10*10+9;}
void Ranges::TrimOtherSelections(size_t r,const SelectionRange &range){owner->Hit(17,r,range.caret.Position());ranges[(r+1)%3]=SelectionRange(range.Start());}
struct OriginalEditor:Model{SelectionPosition PositionMove(Message,SelectionPosition);SelectionRange SelectionMove(Message,size_t);};
struct OwnedEditor:Model{SelectionPosition PositionMove(Message,SelectionPosition);SelectionRange SelectionMove(Message,size_t);};
#define Editor OriginalEditor
#include "notex_reference_editor_position_move.inc"
#include "notex_reference_editor_selection_move.inc"
#undef Editor
#define Editor OwnedEditor
SelectionPosition Editor::PositionMove(Message iMessage,SelectionPosition spCaret){
#include "notex_editor_position_move_body.inc"
}
SelectionRange Editor::SelectionMove(Message iMessage,size_t r){
#include "notex_editor_selection_move_body.inc"
}
#undef Editor
namespace Original{
#include "notex_reference_editor_with_extends.inc"
#include "notex_reference_editor_natural_direction.inc"
#include "notex_reference_editor_rect_extend.inc"
}
namespace Owned{
#include "notex_editor_with_extends.inc"
#include "notex_editor_natural_direction.inc"
#include "notex_editor_rect_extend.inc"
}
bool Compare(){
 size_t cases=0;
 for(int message=2000;message<=3000;++message){
  const auto command=static_cast<Message>(message);
  for(bool rectangle:{false,true})if(Original::WithExtends(command)!=Owned::WithExtends(command)||Original::NaturalDirection(command)!=Owned::NaturalDirection(command)||Original::IsRectExtend(command,rectangle)!=Owned::IsRectExtend(command,rectangle))return false;
  for(int seed=0;seed<24;++seed)for(int throwAt:{-1,1,2,3})for(bool selection:{false,true}){
   OriginalEditor a;OwnedEditor b;
   for(Model *model:{static_cast<Model *>(&a),static_cast<Model *>(&b)}){model->virtualSpaceOptions=static_cast<VirtualSpace>(seed%8);model->mutate=seed%2;model->throwAt=throwAt;for(size_t r=0;r<3;++r)model->sel.ranges[r]=SelectionRange(SelectionPosition(seed*9%101,seed%3),SelectionPosition(seed*7%101,(seed/2)%3));}
   SelectionRange expected,actual;bool failA=false,failB=false;
   try{expected=selection?a.SelectionMove(command,seed%3):SelectionRange(a.PositionMove(command,a.sel.ranges[seed%3].caret));}catch(...){failA=true;}
   try{actual=selection?b.SelectionMove(command,seed%3):SelectionRange(b.PositionMove(command,b.sel.ranges[seed%3].caret));}catch(...){failB=true;}
   bool rangesSame=true;for(size_t r=0;r<3;++r)rangesSame&=a.sel.ranges[r].caret==b.sel.ranges[r].caret&&a.sel.ranges[r].anchor==b.sel.ranges[r].anchor;
   if(failA!=failB||expected.caret!=actual.caret||expected.anchor!=actual.anchor||a.events!=b.events||!rangesSame){std::fprintf(stderr,"navigation mismatch command=%d seed=%d throw=%d selection=%d failed=%d/%d events=%zu/%zu\n",message,seed,throwAt,selection,failA,failB,a.events.size(),b.events.size());return false;}++cases;
  }
 }
 std::printf("PASS editor position/selection motion: %zu command/virtual-space/reentrant/throw cases\n",cases);return true;
}
}
extern "C" bool notex_compare_editor_navigation_reference(){return NotexEditorNavigationReference::Compare();}
