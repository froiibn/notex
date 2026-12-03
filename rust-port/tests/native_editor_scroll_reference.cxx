#include <algorithm>
#include <array>
#include <cmath>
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
#include "notex_editor_scroll_ffi.h"
namespace NotexEditorScrollReference {
using namespace Scintilla;using namespace Scintilla::Internal;
enum class PaintState{notPainting,painting};
struct SelectionState{bool rectangular=false;SelectionRange rectangle{51};Sci::Position caret=43;bool IsRectangular()const{return rectangular;}SelectionRange &Rectangular(){return rectangle;}Sci::Position MainCaret()const{return caret;}};
struct Document{Sci::Position Length()const{return 200;}Sci::Line SciLineFromPosition(Sci::Position p)const{return p/10;}Sci::Position ParaDown(Sci::Position p)const{return std::min<Sci::Position>(p+23,200);}Sci::Position ParaUp(Sci::Position p)const{return std::max<Sci::Position>(p-23,0);}Sci::Position LineEndPosition(Sci::Position p)const{return p/10*10+9;}Sci::Position LineStartPosition(Sci::Position p)const{return p/10*10;}Sci::Position VCHomePosition(Sci::Position p)const{return p/10*10+3;}};
struct Contraction{int hidden=0;Sci::Line DisplayFromDoc(Sci::Line line)const{return line*2;}bool GetVisible(Sci::Line line)const{return line==0||line%3!=hidden;}};
struct Event{int operation;Sci::Position a,b,top,caret;int x,height,slop;bool redrawAll;bool operator==(const Event &v)const{return std::tie(operation,a,b,top,caret,x,height,slop,redrawAll)==std::tie(v.operation,v.a,v.b,v.top,v.caret,v.x,v.height,v.slop,v.redrawAll);}};
struct Model{
 Document document,*pdoc=&document;Contraction contraction,*pcs=&contraction;SelectionState sel;
 struct View{int lineHeight=13;}vs;struct Policies{struct Y{int slop=2;}y;}caretPolicies;
 Sci::Line topLine=3;int xOffset=5,lastXChosen=31;bool willRedrawAll=false,wrap=false,virtualSpace=false;PaintState paintState=PaintState::notPainting;
 int screen=9,scroll=8,throwAt=-1,mutate=0;std::vector<Event> events;
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,topLine,sel.caret,xOffset,vs.lineHeight,caretPolicies.y.slop,willRedrawAll});if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected scroll callback");if(mutate){topLine=(topLine+mutate)%30;xOffset=(xOffset+mutate)%20;caretPolicies.y.slop=(caretPolicies.y.slop+mutate)%4;}}
 Sci::Line MaxScrollPos()const{return 80;}Sci::Line LinesOnScreen()const{return screen;}Sci::Line LinesToScroll()const{return scroll;}
 bool Wrapping()const{return wrap;}bool UserVirtualSpace()const{return virtualSpace;}
 int GetClientRectangle()const{return 123;}
 void SetTopLine(Sci::Line p){topLine=p;Hit(4,p);}
 void StyleAreaBounded(int p,bool){Hit(5,p);}
 void ScrollText(Sci::Line lines){Hit(6,lines);}
 void Redraw(){Hit(7);}
 void SetVerticalScrollPos(){Hit(8);}
 void ContainerNeedsUpdate(Update){Hit(12);}
 void SetHorizontalScrollPos(){Hit(13);}
 void RedrawRect(int p){Hit(14,p);}
 Sci::Position PositionFromLocation(Point p){Hit(24,static_cast<int>(p.x),static_cast<int>(p.y));return std::clamp<Sci::Position>(static_cast<int>(p.y)/vs.lineHeight*10+static_cast<int>(p.x)/4,0,200);}
 SelectionPosition SPositionFromLocation(Point p,bool,bool,bool virtual_){Hit(27,static_cast<int>(p.x),static_cast<int>(p.y));return SelectionPosition(std::clamp<Sci::Position>(static_cast<int>(p.y)/vs.lineHeight*10+static_cast<int>(p.x)/4,0,200),virtual_?3:0);}
 Point LocationFromPosition(Sci::Position p){Hit(28,p);return Point(9,static_cast<double>(p/10*vs.lineHeight)+0.75);}
 void MovePositionTo(SelectionPosition p,Selection::SelTypes s=Selection::SelTypes::none){sel.caret=p.Position();Hit(31,p.Position(),static_cast<int>(s)|(p.VirtualSpace()<<4));}
 Sci::Position StartEndDisplayLine(Sci::Position p,bool start){Hit(35,p,start);return p/5*5+(start?0:4);}
 SelectionPosition MovePositionSoVisible(Sci::Position p,int direction){Hit(36,p,direction);return SelectionPosition(std::max<Sci::Position>(0,p-1));}
};
#define DECLARE_METHODS void ScrollTo(Sci::Line,bool);void HorizontalScrollTo(int);void VerticalCentreCaret();void PageMove(int,Selection::SelTypes,bool);void ParaUpOrDown(int,Selection::SelTypes);Sci::Position HomeWrapPosition(Sci::Position);Sci::Position VCHomeDisplayPosition(Sci::Position);Sci::Position VCHomeWrapPosition(Sci::Position);Sci::Position LineEndWrapPosition(Sci::Position);
struct OriginalEditor:Model{DECLARE_METHODS};struct OwnedEditor:Model{DECLARE_METHODS};
#undef DECLARE_METHODS
#define Editor OriginalEditor
#include "notex_reference_editor_scroll_to.inc"
#include "notex_reference_editor_horizontal_scroll.inc"
#include "notex_reference_editor_centre_caret.inc"
#include "notex_reference_editor_page_move.inc"
#include "notex_reference_editor_paragraph.inc"
#include "notex_reference_editor_home_wrap.inc"
#include "notex_reference_editor_vc_home_display.inc"
#include "notex_reference_editor_vc_home_wrap.inc"
#include "notex_reference_editor_end_wrap.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::ScrollTo(Sci::Line line,bool moveThumb){
#include "notex_editor_scroll_to_body.inc"
}
void Editor::HorizontalScrollTo(int xPos){
#include "notex_editor_horizontal_scroll_body.inc"
}
void Editor::VerticalCentreCaret(){
#include "notex_editor_centre_caret_body.inc"
}
void Editor::PageMove(int direction,Selection::SelTypes selt,bool stuttered){
#include "notex_editor_page_move_body.inc"
}
void Editor::ParaUpOrDown(int direction,Selection::SelTypes selt){
#include "notex_editor_paragraph_body.inc"
}
Sci::Position Editor::HomeWrapPosition(Sci::Position position){
#include "notex_editor_home_wrap_body.inc"
}
Sci::Position Editor::VCHomeDisplayPosition(Sci::Position position){
#include "notex_editor_vc_home_display_body.inc"
}
Sci::Position Editor::VCHomeWrapPosition(Sci::Position position){
#include "notex_editor_vc_home_wrap_body.inc"
}
Sci::Position Editor::LineEndWrapPosition(Sci::Position position){
#include "notex_editor_end_wrap_body.inc"
}
#undef Editor
template<class T>Sci::Position Run(T &editor,int kind,int argument,int selection,bool flag){switch(kind){case 0:editor.ScrollTo(argument,flag);break;case 1:editor.HorizontalScrollTo(argument);break;case 2:editor.VerticalCentreCaret();break;case 3:editor.PageMove(argument,static_cast<Selection::SelTypes>(selection),flag);break;case 4:editor.ParaUpOrDown(argument,static_cast<Selection::SelTypes>(selection));break;case 5:return editor.HomeWrapPosition(argument);case 6:return editor.VCHomeDisplayPosition(argument);case 7:return editor.VCHomeWrapPosition(argument);case 8:return editor.LineEndWrapPosition(argument);}return 0;}
bool Compare(){
 size_t cases=0;
 for(int kind=0;kind<9;++kind)for(int seed=0;seed<72;++seed)for(int throwAt:{-1,1,2,3,4,5,6})for(int argument:{-1,1,17,83})for(int selection:{0,1,2})for(bool flag:{false,true}){
  if((kind==3||kind==4)&&argument!=1&&argument!=-1)continue;
  OriginalEditor a;OwnedEditor b;
  for(Model *model:{static_cast<Model *>(&a),static_cast<Model *>(&b)}){model->topLine=seed%30;model->sel.caret=seed*3%201;model->sel.rectangular=seed%2;model->vs.lineHeight=11+seed%4;model->caretPolicies.y.slop=seed%4;model->screen=3+seed%10;model->scroll=model->screen-1;model->paintState=seed%2?PaintState::painting:PaintState::notPainting;model->wrap=seed%3==0;model->virtualSpace=seed%2;model->throwAt=throwAt;model->mutate=seed%3;model->contraction.hidden=seed%3;}
  Sci::Position expected=0,actual=0;bool failA=false,failB=false;
  try{expected=Run(a,kind,argument,selection,flag);}catch(...){failA=true;}
  try{actual=Run(b,kind,argument,selection,flag);}catch(...){failB=true;}
  if(expected!=actual||failA!=failB||a.events!=b.events||a.topLine!=b.topLine||a.sel.caret!=b.sel.caret||a.xOffset!=b.xOffset||a.willRedrawAll!=b.willRedrawAll){std::fprintf(stderr,"scroll mismatch kind=%d seed=%d throw=%d arg=%d selection=%d flag=%d result=%lld/%lld failures=%d/%d events=%zu/%zu\n",kind,seed,throwAt,argument,selection,flag,static_cast<long long>(expected),static_cast<long long>(actual),failA,failB,a.events.size(),b.events.size());for(const auto &event:a.events)std::fprintf(stderr," A %d %lld %lld\n",event.operation,static_cast<long long>(event.a),static_cast<long long>(event.b));for(const auto &event:b.events)std::fprintf(stderr," B %d %lld %lld\n",event.operation,static_cast<long long>(event.a),static_cast<long long>(event.b));return false;}++cases;
 }
 std::printf("PASS editor scrolling/navigation: %zu paging/stutter/paragraph/wrap/reentrancy/throw cases\n",cases);return true;
}
}
extern "C" bool notex_compare_editor_scroll_reference(){return NotexEditorScrollReference::Compare();}
