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
#include <cmath>
#include "notex_editor_mouse_move_ffi.h"
namespace NotexEditorMouseMoveReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
sptr_t SPtrFromPtr(const void*p){return reinterpret_cast<sptr_t>(p);}
using SelectionRange=Scintilla::Internal::SelectionRange;using Point=Scintilla::Internal::Point;using XYPOSITION=Scintilla::Internal::XYPOSITION;using PRectangle=Scintilla::Internal::PRectangle;
struct Model;
struct Ranges{Model*owner;std::array<SelectionRange,3>ranges;size_t count=3,main=0;SelectionRange rectangle;bool extends=false;bool rectangular=false;Selection::SelTypes selType=Selection::SelTypes::stream;SelectionRange&Range(size_t r){return ranges[r];}SelectionRange&RangeMain(){return ranges[main];}size_t Count()const{return count;}bool IsRectangular()const{return selType==Selection::SelTypes::rectangle||selType==Selection::SelTypes::thin;}SelectionRange&Rectangular(){return rectangle;}void SetMoveExtends(bool value){extends=value;}Sci::Position MainAnchor(){return RangeMain().anchor.Position();}void TentativeSelection(SelectionRange);void CommitTentative();bool Empty()const{for(size_t r=0;r<count;++r)if(!ranges[r].Empty())return false;return true;}Sci::Position MainCaret(){return RangeMain().caret.Position();}SelectionPosition Start()const{auto start=ranges[0].Start();for(size_t r=1;r<count;++r)if(ranges[r].Start()<start)start=ranges[r].Start();return start;}void DropAdditionalRanges();void RemoveDuplicates();void Clear();};
struct Document{Model*owner;int eolMode=0;static std::string TransformLineEnds(std::string_view,int);std::string text="abc def ghi\r\nxyz";std::string_view eol="\r\n";bool readOnly=false;Sci::Position Length()const;bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,std::string_view);bool IsLineEndPosition(Sci::Position)const;Sci::Position MovePositionOutsideChar(Sci::Position,Sci::Position)const;Sci::Position ExtendWordSelect(Sci::Position,int)const;Sci::Position LineStartPosition(Sci::Position)const;bool IsReadOnly()const;bool IsPositionInLineEnd(Sci::Position)const;void DelChar(Sci::Position);Sci::Position BackSpace(Sci::Position,bool);std::string_view EOLString()const;void AnnotationClearAll();void EOLAnnotationClearAll();void MarginClearAll();};
struct UndoGroup{Document*doc;bool needed;explicit UndoGroup(Document*,bool=true);UndoGroup(const UndoGroup&)=delete;~UndoGroup();};
struct View{Model*owner;void ClearAllTabstops();};struct Contraction{Model*owner;void Clear();};
struct Event{int op;Sci::Position a,b;size_t count,main;Sci::Position caret,anchor;bool macro;bool operator==(const Event&v)const{return std::tie(op,a,b,count,main,caret,anchor,macro)==std::tie(v.op,v.a,v.b,v.count,v.main,v.caret,v.anchor,v.macro);}};
struct CaretPolicySlop{CaretPolicy policy;int slop;CaretPolicySlop(CaretPolicy p,int s):policy(p),slop(s){}};struct CaretPolicies{CaretPolicySlop x,y;};
struct Window{enum class Cursor{invalid,text,arrow,up,wait,horizontal,vertical,reverseArrow,hand};};struct Platform{static unsigned int DoubleClickTime(){return 500;}};
template<class T,class...V>bool AnyOf(T value,V...rest){return ((value==rest)||...);}
struct DragText{Model*owner;bool rectangular=false;std::string text="drop";std::string_view AsView()const{return text;}void Clear();};
struct Model{
 struct ViewStyle{int fixedColumnWidth=0;}vs;struct Timer{int ticksToWait=0;static constexpr int tickSize=100;}timer,autoScrollTimer;
 static constexpr int autoScrollDelay=200;bool mouseSelectionRectangularSwitch=true;int topLine=0;
 struct Hotspot{Sci::Position start=0,end=0;bool Empty()const{return start==end;}}hotspot;
 enum class TextUnit{character,word,subLine,wholeLine};TextUnit selectionUnit=TextUnit::character;
 VirtualSpace virtualSpaceOptions=VirtualSpace::None;MarginOption marginOptions=MarginOption::None;
 bool multipleSelection=true,dragDropEnabled=true,wrap=false,marginHandled=false,marginRightHandled=false,marginHit=false,hotspotEnabled=false;
 unsigned int lastClickTime=0;Point lastClick{0,0},doubleClickCloseThreshold{2,2};int xOffset=3,lastXChosen=0;
 Sci::Position originalAnchorPos=0,wordSelectAnchorStartPos=0,wordSelectAnchorEndPos=0,wordSelectInitialCaretPos=0,lineAnchorPos=0,hotSpotClickPos=-1,hoverIndicatorPos=-1;
 DragText drag{this};
 enum class DragDrop{none,initial,dragging};enum class TickReason{caret,scroll,widen,dwell,platform};
 static constexpr int tickerInterval=100,tickerToleranceFraction=10;
 DragDrop inDragDrop=DragDrop::none;bool dropWentOutside=true,mouseCapture=false,dwelling=false;
 struct Caret{bool on=false,active=true;int period=50;}caret;
 SelectionPosition posDrag{-1},posDrop{-1};Point ptMouseLast{-1,-1};int dwellDelay=10,ticksToDwell=123,lastPolicies=0;
 std::vector<std::tuple<int,int,int>>tickers;
 Document document{this},*pdoc=&document;Ranges sel{this};View view{this};Contraction contraction{this},*pcs=&contraction;
 bool additionalSelectionTyping=true,inOverstrike=false,recordingMacro=true,protect=false;MultiPaste multiPasteMode=MultiPaste::Each;int throwAt=-1,mutate=0;std::vector<Event>events;
 void Record(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,sel.count,sel.main,sel.RangeMain().caret.Position(),sel.RangeMain().anchor.Position(),recordingMacro});}
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected input operation");if(mutate&&op==78){hotSpotClickPos=(hotSpotClickPos+mutate)%13;}if(mutate&&op==86){selectionUnit=static_cast<TextUnit>((static_cast<int>(selectionUnit)+mutate)%4);sel.selType=static_cast<Selection::SelTypes>((static_cast<int>(sel.selType)+mutate)%5);multipleSelection=!multipleSelection;}if(mutate&&op==88){hotspotEnabled=!hotspotEnabled;}if(mutate&&op==48){recordingMacro=!recordingMacro;sel.count=1+mutate;sel.main=0;}if(mutate&&op==26){sel.main=0;sel.RangeMain().caret=SelectionPosition(mutate);}}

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
 SelectionPosition SPositionFromLocation(Point p,bool invalid,bool character,bool virtual_=false){Hit(78,static_cast<int>(p.x),static_cast<int>(p.y)*10+invalid+character*2+virtual_*4);if(invalid&&p.x<0)return SelectionPosition(-1);return SelectionPosition(std::clamp<Sci::Position>(static_cast<int>(p.x)/5+static_cast<int>(p.y)*3,0,static_cast<Sci::Position>(pdoc->text.size())),virtual_?2:0);}
 Point LocationFromPosition(SelectionPosition p){Hit(79,p.Position(),p.VirtualSpace());return Point(p.Position()*5+p.VirtualSpace()*2+0.25,p.Position()/10);}
 void NotifyDwelling(Point p,bool state){Hit(80,static_cast<int>(p.x),static_cast<int>(p.y)*10+state);}
 void ClearHotSpotRange(){Hit(81);hotspot={0,0};}
 bool HaveMouseCapture()const{return mouseCapture;}
 void SetMouseCapture(bool on){Hit(82,on);mouseCapture=on;}

 void SetHoverIndicatorPoint(Point p){Hit(90,static_cast<int>(p.x),static_cast<int>(p.y));hoverIndicatorPos=p.x>=8?4:-1;}
 bool NotifyMarginClick(Point p,KeyMod modifiers){Hit(85,static_cast<int>(p.x),static_cast<int>(modifiers));return marginHandled;}
 bool NotifyMarginRightClick(Point p,KeyMod modifiers){Hit(103,static_cast<int>(p.x),static_cast<int>(modifiers));return marginRightHandled;}
 void NotifyIndicatorClick(bool down,Sci::Position p,KeyMod modifiers){Hit(86,p,(down?256:0)|static_cast<int>(modifiers));}
 bool PointInSelMargin(Point p){Hit(104,static_cast<int>(p.x));return marginHit||p.x<0;}
 void SelectAll(){Hit(93);sel.count=1;sel.main=0;sel.RangeMain()=SelectionRange(0,static_cast<Sci::Position>(pdoc->text.size()));}
 void SetSelection(SelectionPosition p){Hit(92,p.Position(),p.VirtualSpace());sel.RangeMain()=SelectionRange(p,sel.RangeMain().anchor);}
 void ChangeMouseCapture(bool on){Hit(105,on);mouseCapture=on;}
 bool Wrapping()const{return wrap;}
 Sci::Position PositionFromLocation(Point p,bool invalid,bool character){return SPositionFromLocation(p,invalid,character,false).Position();}
 void WordSelection(Sci::Position p){Hit(94,p);sel.RangeMain()=SelectionRange(wordSelectAnchorEndPos,wordSelectAnchorStartPos);}
 void LineSelection(Sci::Position p,Sci::Position anchor,bool whole){Hit(95,p,anchor*2+whole);sel.RangeMain()=SelectionRange(p,anchor);}
 void NotifyDoubleClick(Point p,KeyMod modifiers){Hit(88,static_cast<int>(p.x),static_cast<int>(modifiers));}
 bool PositionIsHotspot(Sci::Position p){Hit(106,p);return hotspotEnabled&&p>=0;}
 void NotifyHotSpotDoubleClicked(Sci::Position p,KeyMod modifiers){Hit(107,p,static_cast<int>(modifiers));}
 void SetDragPosition(SelectionPosition p){Hit(91,p.Position(),p.VirtualSpace());posDrag=p;}
 bool PointIsHotspot(Point p){Hit(108,static_cast<int>(p.x));return hotspotEnabled&&p.x>=0;}
 void NotifyHotSpotClicked(Sci::Position p,KeyMod modifiers){Hit(87,p,static_cast<int>(modifiers));}
 ptrdiff_t SelectionFromPoint(Point p){Hit(109,static_cast<int>(p.x));return p.x>=0&&static_cast<int>(p.x)%3==0?static_cast<ptrdiff_t>(sel.main):-1;}
 void DropSelection(size_t part){Hit(96,part);for(size_t r=part;r+1<sel.count;++r)sel.ranges[r]=sel.ranges[r+1];if(sel.count>1)--sel.count;sel.main=0;}
 void InvalidateSelection(SelectionRange range,bool whole){Hit(97,range.caret.Position(),range.anchor.Position()*2+whole);}
 void Redraw(){Hit(110);}
 void SetRectangularRange(){Hit(100);}
 void InvalidateRange(Sci::Position start,Sci::Position end){Hit(111,start,end);}
 void NotifyHotSpotReleaseClick(Sci::Position p,KeyMod modifiers){Hit(112,p,static_cast<int>(modifiers));}
 Window::Cursor GetMarginCursor(Point p){Hit(113,static_cast<int>(p.x));return Window::Cursor::reverseArrow;}
 void DisplayCursor(Window::Cursor cursor){Hit(89,static_cast<int>(cursor));}
 void DropAt(SelectionPosition p,std::string_view text,bool moving,bool rectangular){Hit(101,p.Position(),moving*2+rectangular);pdoc->InsertString(p.Position(),text);}

 void DwellEnd(bool moved){Hit(120,moved);ticksToDwell=moved?dwellDelay:TimeForever;if(dwelling&&dwellDelay<TimeForever){dwelling=false;NotifyDwelling(ptMouseLast,dwelling);}FineTickerCancel(TickReason::dwell);if(mutate)ptMouseLast=Point(1,1);}
 bool DragThreshold(Point first,Point last){const Point difference=first-last;return difference.x*difference.x+difference.y*difference.y>16.;}
 void CopySelectionRange(DragText*target){Hit(121);target->text=pdoc->text;target->rectangular=sel.IsRectangular();}
 void StartDrag(){Hit(122);inDragDrop=DragDrop::dragging;}
 Scintilla::Internal::PRectangle GetClientRectangle(){Hit(123);return Scintilla::Internal::PRectangle(0,0,20,10);}
 Point GetVisibleOriginInMain(){Hit(124);return Point(2.5,1.25);}
 Sci::Line DisplayFromPosition(Sci::Position p){Hit(125,p);return p/5;}
 Sci::Line LinesOnScreen()const{return 5;}
 void ScrollTo(Sci::Line line){topLine=static_cast<int>(line);Hit(126,line);}
 bool PointInSelection(Point p){Hit(127,static_cast<int>(p.x),static_cast<int>(p.y));return p.x>=3&&p.x<=15;}
 bool SelectionEmpty()const{return sel.Empty();}
 void SetHotSpotRange(Point p){Hit(128,static_cast<int>(p.x));hotspot={0,4};}
 void InvalidateWholeSelection(){Hit(8);}
 bool RangeContainsProtected(const SelectionRange&range){Hit(12,range.Start().Position(),range.Length());return protect&&range.Start().Position()%4==0;}
 bool RangeContainsProtected(Sci::Position a,Sci::Position b){Hit(13,a,b);return protect&&a%4==0;}
 SelectionPosition RealizeVirtualSpace(SelectionPosition p){Hit(15,p.Position(),p.VirtualSpace());if(p.VirtualSpace()){const auto count=pdoc->InsertString(p.Position(),std::string(static_cast<size_t>(p.VirtualSpace()),' '));p.Add(count);p.SetVirtualSpace(0);}return p;}
 void ThinRectangularRange(){Hit(22);}
 void ShowCaretAtCurrentPosition(){Hit(24);}
 void ContainerNeedsUpdate(Update){Hit(25);}
 void ClaimSelection(){Hit(26);}
 void SetHoverIndicatorPosition(Sci::Position p){Hit(28,p);hoverIndicatorPos=p;}
 void SetTopLine(Sci::Line p){Hit(38,p);}
 void SetVerticalScrollPos(){Hit(39);}
 void InvalidateStyleRedraw(){Hit(40);}
 void RefreshStyleData(){Hit(41);}
 void SetEmptySelection(Sci::Position p){Hit(45,p);sel.count=1;sel.main=0;sel.RangeMain()=SelectionRange(p);}
 void NotifyChar(int ch,CharacterSource){Hit(48,ch);}
 void NotifyMacroRecord(Message,uptr_t,sptr_t text){Hit(50,*reinterpret_cast<const unsigned char*>(text));}
 void SetLastXChosen(){Hit(51);lastXChosen=123;}
 void SetScrollBars(){Hit(52);}
 void EnsureCaretVisible(bool margin=true,bool vert=true,bool horiz=true){Hit(53,margin,vert*2+horiz);}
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

bool Document::IsLineEndPosition(Sci::Position p)const{owner->Hit(114,p);return p%5==0;}
Sci::Position Document::MovePositionOutsideChar(Sci::Position p,Sci::Position direction)const{owner->Hit(115,p,direction);return p;}
Sci::Position Document::ExtendWordSelect(Sci::Position p,int direction)const{owner->Hit(116,p,direction);return direction<0?p/3*3:p/3*3+3;}
Sci::Position Document::LineStartPosition(Sci::Position p)const{owner->Hit(117,p);return p/5*5;}
void Ranges::TentativeSelection(SelectionRange range){owner->Hit(98,range.caret.Position(),range.anchor.Position());if(count<3){ranges[count++]=range;main=count-1;}else RangeMain()=range;}
void Ranges::CommitTentative(){owner->Hit(99);}
void DragText::Clear(){owner->Hit(102);text.clear();}
#include "notex_reference_editor_mouse_close.inc"
#include "notex_reference_editor_mouse_virtual.inc"

struct OriginalEditor:Model{void ButtonMoveWithModifiers(Point,unsigned int,KeyMod);};struct OwnedEditor:Model{void ButtonMoveWithModifiers(Point,unsigned int,KeyMod);};
#define Editor OriginalEditor
#include "notex_reference_editor_button_move.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::ButtonMoveWithModifiers(Point pt,unsigned int,KeyMod modifiers){
#include "notex_editor_button_move_body.inc"
}
#undef Editor
void Initialise(Model&editor,int seed,int throwAt){editor.sel.count=1+seed%3;editor.sel.main=seed%editor.sel.count;editor.sel.selType=static_cast<Selection::SelTypes>(seed%5);editor.sel.rectangle=SelectionRange(SelectionPosition(8,1),SelectionPosition(3,2));editor.throwAt=throwAt;editor.mutate=seed%3;editor.marginHit=seed%7==0;editor.hotspotEnabled=seed%3==0;editor.selectionUnit=static_cast<Model::TextUnit>(seed%4);editor.virtualSpaceOptions=static_cast<VirtualSpace>(seed%8);editor.dragDropEnabled=seed%2;editor.originalAnchorPos=seed%10;editor.wordSelectInitialCaretPos=seed%12;editor.lineAnchorPos=seed%13;editor.hotSpotClickPos=seed%2?-1:7;editor.hoverIndicatorPos=seed%2?-1:4;editor.mouseCapture=seed%3==0;editor.inDragDrop=static_cast<Model::DragDrop>(seed%3);editor.drag.rectangular=seed%2;editor.mouseSelectionRectangularSwitch=seed%2;editor.vs.fixedColumnWidth=seed%3?10:0;editor.autoScrollTimer.ticksToWait=std::array{-100,0,50,100,150}[seed%5];editor.posDrag=SelectionPosition(seed%2?-1:7,seed%3);editor.ptMouseLast=Point(seed%5,seed%3);editor.dwellDelay=std::array{0,10,TimeForever-1,TimeForever,TimeForever+1}[seed%5];editor.dwelling=seed%2;editor.hotspot={0,seed%3?4:0};for(size_t r=0;r<3;++r){const Sci::Position caret=(seed+r*3)%12,anchor=seed%2?caret:(seed+r*5)%12;editor.sel.ranges[r]=SelectionRange(SelectionPosition(caret,seed%3),SelectionPosition(anchor,(seed/3)%3));}}
bool Compare(){size_t cases=0;for(int seed=0;seed<72;++seed)for(int throwAt:{-1,1,2,3,4,5,6,8,12,16})for(int modifiers=0;modifiers<8;++modifiers)for(double x:{-2.,0.,4.25,10.,21.})for(double y:{-5.,-1.25,0.,8.75,20.}){
 OriginalEditor a;OwnedEditor b;Initialise(a,seed,throwAt);Initialise(b,seed,throwAt);const Point point(x,y);bool failA=false,failB=false;try{a.ButtonMoveWithModifiers(point,0,static_cast<KeyMod>(modifiers));}catch(...){failA=true;}try{b.ButtonMoveWithModifiers(point,0,static_cast<KeyMod>(modifiers));}catch(...){failB=true;}
 if(failA!=failB||a.events!=b.events||a.sel.ranges!=b.sel.ranges||a.sel.count!=b.sel.count||a.sel.main!=b.sel.main||a.sel.selType!=b.sel.selType||!(a.sel.rectangle==b.sel.rectangle)||a.ptMouseLast!=b.ptMouseLast||a.inDragDrop!=b.inDragDrop||a.posDrag!=b.posDrag||a.wordSelectInitialCaretPos!=b.wordSelectInitialCaretPos||a.mouseCapture!=b.mouseCapture||a.drag.text!=b.drag.text||a.autoScrollTimer.ticksToWait!=b.autoScrollTimer.ticksToWait||a.ticksToDwell!=b.ticksToDwell||a.dwelling!=b.dwelling||a.tickers!=b.tickers||a.topLine!=b.topLine||a.hotSpotClickPos!=b.hotSpotClickPos||a.hoverIndicatorPos!=b.hoverIndicatorPos||a.hotspot.start!=b.hotspot.start||a.hotspot.end!=b.hotspot.end){std::fprintf(stderr,"mouse move mismatch seed=%d throw=%d mods=%d point=%g,%g failures=%d/%d events=%zu/%zu\n",seed,throwAt,modifiers,x,y,failA,failB,a.events.size(),b.events.size());for(const auto&e:a.events)std::fprintf(stderr," A %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));for(const auto&e:b.events)std::fprintf(stderr," B %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));return false;}++cases;
 }std::printf("PASS editor mouse movement: %zu drag/word/rectangle/autoscroll/dwell/hotspot/cursor/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_mouse_move_reference(){return NotexEditorMouseMoveReference::Compare();}
