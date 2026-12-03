#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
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
#include "Geometry.h"
#include "notex_editor_pointer_ffi.h"
namespace NotexEditorPointerReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
sptr_t SPtrFromPtr(const void*p){return reinterpret_cast<sptr_t>(p);}
using SelectionRange=Scintilla::Internal::SelectionRange;using Point=Scintilla::Internal::Point;using XYPOSITION=Scintilla::Internal::XYPOSITION;
struct Model;
struct Ranges{Model*owner;std::array<SelectionRange,3>ranges;size_t count=3,main=0;bool rectangular=false;Selection::SelTypes selType=Selection::SelTypes::stream;SelectionRange&Range(size_t r){return ranges[r];}SelectionRange&RangeMain(){return ranges[main];}size_t Count()const{return count;}bool IsRectangular()const{return rectangular;}bool Empty()const{for(size_t r=0;r<count;++r)if(!ranges[r].Empty())return false;return true;}Sci::Position MainCaret(){return RangeMain().caret.Position();}SelectionPosition Start()const{auto start=ranges[0].Start();for(size_t r=1;r<count;++r)if(ranges[r].Start()<start)start=ranges[r].Start();return start;}void DropAdditionalRanges();void RemoveDuplicates();void Clear();};
struct Document{Model*owner;int eolMode=0;static std::string TransformLineEnds(std::string_view,int);std::string text="abc def ghi\r\nxyz";std::string_view eol="\r\n";bool readOnly=false;Sci::Position Length()const;bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,std::string_view);bool IsReadOnly()const;bool IsPositionInLineEnd(Sci::Position)const;void DelChar(Sci::Position);Sci::Position BackSpace(Sci::Position,bool);std::string_view EOLString()const;void AnnotationClearAll();void EOLAnnotationClearAll();void MarginClearAll();};
struct UndoGroup{Document*doc;bool needed;explicit UndoGroup(Document*,bool=true);UndoGroup(const UndoGroup&)=delete;~UndoGroup();};
struct View{Model*owner;void ClearAllTabstops();};struct Contraction{Model*owner;void Clear();};
struct Event{int op;Sci::Position a,b;size_t count,main;Sci::Position caret,anchor;bool macro;bool operator==(const Event&v)const{return std::tie(op,a,b,count,main,caret,anchor,macro)==std::tie(v.op,v.a,v.b,v.count,v.main,v.caret,v.anchor,v.macro);}};
struct CaretPolicySlop{CaretPolicy policy;int slop;CaretPolicySlop(CaretPolicy p,int s):policy(p),slop(s){}};struct CaretPolicies{CaretPolicySlop x,y;};
struct Model{
 enum class DragDrop{none,initial,dragging};enum class TickReason{caret,scroll,widen,dwell,platform};
 static constexpr int tickerInterval=100,tickerToleranceFraction=10;
 DragDrop inDragDrop=DragDrop::none;bool dropWentOutside=true,mouseCapture=false,dwelling=false;
 struct Caret{bool on=false,active=true;int period=50;}caret;
 SelectionPosition posDrag{-1},posDrop{-1};Point ptMouseLast{-1,-1};int dwellDelay=10,ticksToDwell=123,lastPolicies=0;
 std::vector<std::tuple<int,int,int>>tickers;
 Document document{this},*pdoc=&document;Ranges sel{this};View view{this};Contraction contraction{this},*pcs=&contraction;
 bool additionalSelectionTyping=true,inOverstrike=false,recordingMacro=true,protect=false;MultiPaste multiPasteMode=MultiPaste::Each;int throwAt=-1,mutate=0;std::vector<Event>events;
 void Record(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,sel.count,sel.main,sel.RangeMain().caret.Position(),sel.RangeMain().anchor.Position(),recordingMacro});}
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected input operation");if(mutate&&op==48){recordingMacro=!recordingMacro;sel.count=1+mutate;sel.main=0;}if(mutate&&op==26){sel.main=0;sel.RangeMain().caret=SelectionPosition(mutate);}}

 SelectionPosition SelectionStart(){return sel.RangeMain().Start();}SelectionPosition SelectionEnd(){return sel.RangeMain().End();}
 void ClearSelection(){Hit(69);for(size_t r=0;r<sel.count;++r){auto &range=sel.Range(r);if(!range.Empty()){pdoc->DeleteChars(range.Start().Position(),range.Length());range=SelectionRange(range.Start());}}}
 void PasteRectangular(SelectionPosition p,std::string_view text){Hit(70,p.Position(),text.size());pdoc->InsertString(p.Position(),text);}
 void SetEmptySelection(SelectionPosition p){Hit(71,p.Position(),p.VirtualSpace());sel.count=1;sel.main=0;sel.RangeMain()=SelectionRange(p);}
 void SetSelection(SelectionPosition p,SelectionPosition a){Hit(72,p.Position(),a.Position());sel.RangeMain()=SelectionRange(p,a);}
 SelectionPosition MovePositionOutsideChar(SelectionPosition p,Sci::Position direction,bool=true){Hit(73,p.Position(),direction);if(p.Position()>=0&&p.Position()%5==0){p.SetPosition(std::clamp<Sci::Position>(p.Position()+(direction<0?-1:1),0,static_cast<Sci::Position>(pdoc->text.size())));}return p;}
 Sci::Position MovePositionOutsideChar(Sci::Position p,Sci::Position direction,bool end=true){return MovePositionOutsideChar(SelectionPosition(p),direction,end).Position();}
 void MovedCaret(SelectionPosition p,SelectionPosition old,bool,CaretPolicies policies){Hit(74,p.Position(),old.Position());lastPolicies=policies.x.slop*1000+policies.y.slop;if(mutate)caret.period+=mutate;}
 void FineTickerCancel(TickReason reason){Hit(75,static_cast<int>(reason));if(reason==TickReason::caret&&mutate)caret.active=!caret.active;}
 void FineTickerStart(TickReason reason,int interval,int tolerance){Hit(76,interval,static_cast<int>(reason)*10000+tolerance);tickers.emplace_back(static_cast<int>(reason),interval,tolerance);}
 void InvalidateCaret(){Hit(77);}
 SelectionPosition SPositionFromLocation(Point p,bool invalid,bool character,bool=false){Hit(78,static_cast<int>(p.x),static_cast<int>(p.y)*10+invalid+character*2);if(invalid&&p.x<0)return SelectionPosition(-1);return SelectionPosition(std::clamp<Sci::Position>(static_cast<int>(p.x)/5+static_cast<int>(p.y)*3,0,static_cast<Sci::Position>(pdoc->text.size())));}
 Point LocationFromPosition(SelectionPosition p){Hit(79,p.Position(),p.VirtualSpace());return Point(p.Position()*5+p.VirtualSpace()*2+0.25,p.Position()/10);}
 void NotifyDwelling(Point p,bool state){Hit(80,static_cast<int>(p.x),static_cast<int>(p.y)*10+state);}
 void ClearHotSpotRange(){Hit(81);}
 bool HaveMouseCapture()const{return mouseCapture;}
 void SetMouseCapture(bool on){Hit(82,on);mouseCapture=on;}
 void InvalidateWholeSelection(){Hit(8);}
 bool RangeContainsProtected(const SelectionRange&range){Hit(12,range.Start().Position(),range.Length());return protect&&range.Start().Position()%4==0;}
 bool RangeContainsProtected(Sci::Position a,Sci::Position b){Hit(13,a,b);return protect&&a%4==0;}
 SelectionPosition RealizeVirtualSpace(SelectionPosition p){Hit(15,p.Position(),p.VirtualSpace());if(p.VirtualSpace()){const auto count=pdoc->InsertString(p.Position(),std::string(static_cast<size_t>(p.VirtualSpace()),' '));p.Add(count);p.SetVirtualSpace(0);}return p;}
 void ThinRectangularRange(){Hit(22);}
 void ShowCaretAtCurrentPosition(){Hit(24);}
 void ContainerNeedsUpdate(Update){Hit(25);}
 void ClaimSelection(){Hit(26);}
 void SetHoverIndicatorPosition(Sci::Position p){Hit(28,p);}
 void SetTopLine(Sci::Line p){Hit(38,p);}
 void SetVerticalScrollPos(){Hit(39);}
 void InvalidateStyleRedraw(){Hit(40);}
 void RefreshStyleData(){Hit(41);}
 void SetEmptySelection(Sci::Position p){Hit(45,p);sel.count=1;sel.main=0;sel.RangeMain()=SelectionRange(p);}
 void NotifyChar(int ch,CharacterSource){Hit(48,ch);}
 void NotifyMacroRecord(Message,uptr_t,sptr_t text){Hit(50,*reinterpret_cast<const unsigned char*>(text));}
 void SetLastXChosen(){Hit(51);}
 void SetScrollBars(){Hit(52);}
 void EnsureCaretVisible(){Hit(53);}
 void Shift(bool insert,Sci::Position start,Sci::Position length){for(auto&range:sel.ranges)for(SelectionPosition*p:{&range.caret,&range.anchor}){auto value=p->Position();if(insert){if(value>=start)p->Add(length);}else{if(value>=start)p->Add(value>=start+length?-length:start-value);}}}
};
void Ranges::DropAdditionalRanges(){owner->Hit(9);ranges[0]=ranges[main];main=0;count=1;}
void Ranges::RemoveDuplicates(){owner->Hit(23);}
void Ranges::Clear(){owner->Hit(37);count=1;main=0;rectangular=false;ranges[0]=SelectionRange(0);}
Sci::Position Document::Length()const{owner->Hit(29);return text.size();}
bool Document::DeleteChars(Sci::Position position,Sci::Position length){owner->Hit(30,position,length);if(readOnly||position<0||length<0||static_cast<size_t>(position)>text.size())return false;length=std::min<Sci::Position>(length,static_cast<Sci::Position>(text.size())-position);text.erase(static_cast<size_t>(position),static_cast<size_t>(length));owner->Shift(false,position,length);return true;}
Sci::Position Document::InsertString(Sci::Position position,std::string_view value){owner->Hit(44,position,value.size());if(readOnly||position<0||static_cast<size_t>(position)>text.size())return 0;text.insert(static_cast<size_t>(position),value);owner->Shift(true,position,value.size());return value.size();}
bool Document::IsReadOnly()const{owner->Hit(31);return readOnly;}
bool Document::IsPositionInLineEnd(Sci::Position p)const{owner->Hit(20,p);return p>=0&&static_cast<size_t>(p)<text.size()&&(text[p]=='\r'||text[p]=='\n');}
void Document::DelChar(Sci::Position p){owner->Hit(19,p);DeleteChars(p,1);}
Sci::Position Document::BackSpace(Sci::Position p,bool allow){owner->Hit(18,p,allow);if(p<=0)return -1;if(!allow&&p>0&&static_cast<size_t>(p)<=text.size()&&(text[p-1]=='\r'||text[p-1]=='\n'))return -1;return DeleteChars(p-1,1)?p-1:-1;}
std::string_view Document::EOLString()const{owner->Hit(46);return eol;}
void Document::AnnotationClearAll(){owner->Hit(33);}void Document::EOLAnnotationClearAll(){owner->Hit(34);}void Document::MarginClearAll(){owner->Hit(35);}
UndoGroup::UndoGroup(Document*doc_,bool need):doc(doc_),needed(need){if(needed)doc->owner->Record(10);}
UndoGroup::~UndoGroup(){if(needed)doc->owner->Record(11);}
void View::ClearAllTabstops(){owner->Hit(36);}void Contraction::Clear(){owner->Hit(32);}

std::string Document::TransformLineEnds(std::string_view value,int mode){std::string out;for(size_t i=0;i<value.size();++i){if(value[i]=='\r'||value[i]=='\n'){if(value[i]=='\r'&&i+1<value.size()&&value[i+1]=='\n')++i;out+=mode==0?"\r\n":mode==1?"\r":"\n";}else out+=value[i];}return out;}
#define DECLARE_METHODS void SetDragPosition(SelectionPosition);void DropAt(SelectionPosition,std::string_view,bool,bool);bool PositionInSelection(Sci::Position);bool PointInSelection(Point);ptrdiff_t SelectionFromPoint(Point);void DwellEnd(bool);void MouseLeave();void ChangeMouseCapture(bool);bool DragThreshold(Point,Point);
struct OriginalEditor:Model{DECLARE_METHODS};struct OwnedEditor:Model{DECLARE_METHODS};
#undef DECLARE_METHODS
#define Editor OriginalEditor
#include "notex_reference_editor_drag_position.inc"
#include "notex_reference_editor_drop_at.inc"
#include "notex_reference_editor_position_in_selection.inc"
#include "notex_reference_editor_point_in_selection.inc"
#include "notex_reference_editor_selection_from_point.inc"
#include "notex_reference_editor_dwell_end.inc"
#include "notex_reference_editor_mouse_leave.inc"
#include "notex_reference_editor_mouse_capture.inc"
#include "notex_reference_editor_drag_threshold.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::SetDragPosition(SelectionPosition newPos){
#include "notex_editor_drag_position_body.inc"
}
void Editor::DropAt(SelectionPosition position,std::string_view value,bool moving,bool rectangular){
#include "notex_editor_drop_at_body.inc"
}
bool Editor::PositionInSelection(Sci::Position pos){
#include "notex_editor_position_in_selection_body.inc"
}
bool Editor::PointInSelection(Point pt){
#include "notex_editor_point_in_selection_body.inc"
}
ptrdiff_t Editor::SelectionFromPoint(Point pt){
#include "notex_editor_selection_from_point_body.inc"
}
void Editor::DwellEnd(bool mouseMoved){
#include "notex_editor_dwell_end_body.inc"
}
void Editor::MouseLeave(){
#include "notex_editor_mouse_leave_body.inc"
}
void Editor::ChangeMouseCapture(bool on){
#include "notex_editor_mouse_capture_body.inc"
}
bool Editor::DragThreshold(Point ptStart,Point ptNow){
#include "notex_editor_drag_threshold_body.inc"
}
#undef Editor
void Initialise(Model&editor,int seed,int throwAt){editor.sel.count=1+seed%3;editor.sel.main=seed%editor.sel.count;editor.sel.selType=static_cast<Selection::SelTypes>(seed%5);editor.sel.rectangular=seed%5==0;editor.throwAt=throwAt;editor.mutate=seed%3;editor.document.readOnly=seed%7==0;editor.document.eolMode=seed%3;editor.inDragDrop=static_cast<Model::DragDrop>(seed%3);editor.caret.active=seed%2;editor.caret.period=(seed%3)*20;editor.dwellDelay=std::array{0,1,TimeForever-1,TimeForever,TimeForever+1}[seed%5];editor.dwelling=seed%2;editor.mouseCapture=seed%3==0;editor.ptMouseLast=Point(seed/2.,seed/3.);editor.posDrag=SelectionPosition(seed%3==0?-1:seed%12,seed%2);for(size_t r=0;r<3;++r){const Sci::Position caret=(seed+r*3)%12,anchor=seed%2?caret:(seed+r*5)%12;editor.sel.ranges[r]=SelectionRange(SelectionPosition(caret,seed%3),SelectionPosition(anchor,(seed/3)%3));}}
template<class T>ptrdiff_t Run(T&editor,int kind,int argument,bool moving,bool rectangular){const Point point(argument*2.25,1.5);const SelectionPosition pos(argument,1);switch(kind){case 0:editor.SetDragPosition(pos);break;case 1:editor.DropAt(pos,"a\r\nb\rc\n",moving,rectangular);break;case 2:return editor.PositionInSelection(argument);case 3:return editor.PointInSelection(point);case 4:return editor.SelectionFromPoint(point);case 5:editor.DwellEnd(moving);break;case 6:editor.MouseLeave();break;case 7:editor.ChangeMouseCapture(moving);break;case 8:return editor.DragThreshold(point,Point(3.5,2.25));}return 0;}
bool Compare(){size_t cases=0;for(int kind=0;kind<9;++kind)for(int seed=0;seed<60;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8})for(int argument:{-1,0,1,4,7,12,15})for(bool moving:{false,true})for(bool rectangular:{false,true}){
 OriginalEditor a;OwnedEditor b;Initialise(a,seed,throwAt);Initialise(b,seed,throwAt);bool failA=false,failB=false;ptrdiff_t expected=0,actual=0;try{expected=Run(a,kind,argument,moving,rectangular);}catch(...){failA=true;}try{actual=Run(b,kind,argument,moving,rectangular);}catch(...){failB=true;}
 if(failA!=failB||expected!=actual||a.events!=b.events||a.sel.ranges!=b.sel.ranges||a.sel.count!=b.sel.count||a.sel.main!=b.sel.main||a.document.text!=b.document.text||a.posDrag!=b.posDrag||a.posDrop!=b.posDrop||a.ptMouseLast!=b.ptMouseLast||a.caret.on!=b.caret.on||a.caret.active!=b.caret.active||a.caret.period!=b.caret.period||a.dropWentOutside!=b.dropWentOutside||a.dwelling!=b.dwelling||a.ticksToDwell!=b.ticksToDwell||a.mouseCapture!=b.mouseCapture||a.lastPolicies!=b.lastPolicies||a.tickers!=b.tickers){std::fprintf(stderr,"pointer mismatch kind=%d seed=%d throw=%d arg=%d moving=%d rect=%d result=%lld/%lld failures=%d/%d events=%zu/%zu\n",kind,seed,throwAt,argument,moving,rectangular,static_cast<long long>(expected),static_cast<long long>(actual),failA,failB,a.events.size(),b.events.size());for(const auto&e:a.events)std::fprintf(stderr," A %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));for(const auto&e:b.events)std::fprintf(stderr," B %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));return false;}++cases;
 }std::printf("PASS editor pointer/drag: %zu hit/edge/drop/move/VS/readonly/undo/dwell/timer/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_pointer_reference(){return NotexEditorPointerReference::Compare();}
