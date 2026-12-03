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
#include "Geometry.h"
#include "Selection.h"
#include "notex_editor_positioning_ffi.h"
namespace NotexEditorPositioningReference{
using SelectionPosition=Scintilla::Internal::SelectionPosition;using Point=Scintilla::Internal::Point;
struct Model;
struct Document{Model*owner;Sci::Position Length()const;bool IsLineEndPosition(Sci::Position)const;Sci::Position MovePositionOutsideChar(Sci::Position,Sci::Position,bool)const;int StyleIndexAt(Sci::Position)const;Sci::Line SciLineFromPosition(Sci::Position)const;Sci::Position LineStart(Sci::Line)const;Sci::Position LineEnd(Sci::Line)const;};
struct Contraction{Model*owner;int hidden=0;bool GetVisible(Sci::Line)const;Sci::Line DisplayFromDoc(Sci::Line)const;Sci::Line LinesDisplayed()const;Sci::Line DocFromDisplay(Sci::Line)const;};
struct Event{int op;Sci::Position a,b;int x;bool operator==(const Event&v)const{return std::tie(op,a,b,x)==std::tie(v.op,v.a,v.b,v.x);}};
struct Model{
 Document document{this},*pdoc=&document;Contraction contraction{this},*pcs=&contraction;
 struct View{struct Style{bool protect=false;bool IsProtected()const{return protect;}};std::array<Style,2>styles;bool active=false;bool ProtectionActive()const{return active;}}vs;
 int xOffset=5,lastXChosen=0,throwAt=-1,mutate=0;std::vector<Event>events;
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,xOffset});if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected positioning query");if(op==12&&mutate)xOffset+=mutate;}
 Point PointMainCaret(){Hit(12);return Point(mutate?-7.75:7.75,0);}
};
Sci::Position Document::Length()const{owner->Hit(0);return 100;}
bool Document::IsLineEndPosition(Sci::Position p)const{owner->Hit(1,p);return p==100||p%10==9;}
Sci::Position Document::MovePositionOutsideChar(Sci::Position p,Sci::Position direction,bool lineEnd)const{owner->Hit(2,p,direction*2+lineEnd);return p%7==0?std::clamp<Sci::Position>(p+(direction<0?-1:1),0,100):p;}
int Document::StyleIndexAt(Sci::Position p)const{owner->Hit(4,p);return (p>=15&&p<=27)||(p>=70&&p<=80)?0:1;}
Sci::Line Document::SciLineFromPosition(Sci::Position p)const{owner->Hit(5,p);return p/10;}
Sci::Position Document::LineStart(Sci::Line line)const{owner->Hit(10,line);return line*10;}
Sci::Position Document::LineEnd(Sci::Line line)const{owner->Hit(11,line);return line*10+9;}
bool Contraction::GetVisible(Sci::Line line)const{owner->Hit(6,line);return line%3!=hidden;}
Sci::Line Contraction::DisplayFromDoc(Sci::Line line)const{owner->Hit(7,line);return line/2;}
Sci::Line Contraction::LinesDisplayed()const{owner->Hit(8);return 10;}
Sci::Line Contraction::DocFromDisplay(Sci::Line line)const{owner->Hit(9,line);return line*2;}
#define DECLARE_METHODS SelectionPosition ClampPositionIntoDocument(SelectionPosition)const;SelectionPosition MovePositionOutsideChar(SelectionPosition,Sci::Position,bool=true)const;SelectionPosition MovePositionSoVisible(SelectionPosition,int);void SetLastXChosen();
struct OriginalEditor:Model{DECLARE_METHODS};struct OwnedEditor:Model{DECLARE_METHODS};
#undef DECLARE_METHODS
#define Editor OriginalEditor
#include "notex_reference_editor_clamp_position.inc"
#include "notex_reference_editor_outside_character.inc"
#include "notex_reference_editor_visible_position.inc"
#include "notex_reference_editor_last_x.inc"
#undef Editor
#define Editor OwnedEditor
SelectionPosition Editor::ClampPositionIntoDocument(SelectionPosition sp)const{
#include "notex_editor_clamp_position_body.inc"
}
SelectionPosition Editor::MovePositionOutsideChar(SelectionPosition pos,Sci::Position moveDir,bool checkLineEnd)const{
#include "notex_editor_outside_character_body.inc"
}
SelectionPosition Editor::MovePositionSoVisible(SelectionPosition pos,int moveDir){
#include "notex_editor_visible_position_body.inc"
}
void Editor::SetLastXChosen(){
#include "notex_editor_last_x_body.inc"
}
#undef Editor
template<class T>SelectionPosition Run(T&editor,int kind,int argument,int direction,bool end){const SelectionPosition pos(argument,2);switch(kind){case 0:return editor.ClampPositionIntoDocument(pos);case 1:return editor.MovePositionOutsideChar(pos,direction,end);case 2:return editor.MovePositionSoVisible(pos,direction);default:editor.SetLastXChosen();return SelectionPosition();}}
bool Compare(){size_t cases=0;for(int kind=0;kind<4;++kind)for(int seed=0;seed<12;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8})for(int argument:{-2,0,7,15,27,70,80,99,100,102})for(int direction:{-17,-1,0,1,17})for(bool end:{false,true}){
 OriginalEditor a;OwnedEditor b;for(Model*model:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){model->vs.active=seed%2;model->vs.styles[0].protect=seed%3!=0;model->vs.styles[1].protect=seed%5==0;model->contraction.hidden=seed%3;model->throwAt=throwAt;model->mutate=seed%3;}
 bool failA=false,failB=false;SelectionPosition expected,actual;try{expected=Run(a,kind,argument,direction,end);}catch(...){failA=true;}try{actual=Run(b,kind,argument,direction,end);}catch(...){failB=true;}
 if(failA!=failB||expected!=actual||a.events!=b.events||a.lastXChosen!=b.lastXChosen||a.xOffset!=b.xOffset){std::fprintf(stderr,"positioning mismatch kind=%d seed=%d throw=%d arg=%d direction=%d end=%d result=%lld/%lld VS=%lld/%lld failures=%d/%d events=%zu/%zu\n",kind,seed,throwAt,argument,direction,end,static_cast<long long>(expected.Position()),static_cast<long long>(actual.Position()),static_cast<long long>(expected.VirtualSpace()),static_cast<long long>(actual.VirtualSpace()),failA,failB,a.events.size(),b.events.size());return false;}++cases;
 }std::printf("PASS editor positioning: %zu clamp/protection/folding/sticky-X/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_positioning_reference(){return NotexEditorPositioningReference::Compare();}
