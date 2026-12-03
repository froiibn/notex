// Original complete Editor command methods versus the Rust-owned routing layer.
// Queries are inert; every observable editor action can re-enter/mutate or throw.
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "ScintillaMessages.h"
#include "notex_editor_commands_ffi.h"
namespace NotexEditorCommandsReference {
using namespace Scintilla;
template<class T,class... V>bool AnyOf(T value,V... candidates){return ((value==candidates)||...);}
struct Selection {enum class SelTypes{none,stream,rectangle,lines,thin};};
struct TestPosition {ptrdiff_t value;ptrdiff_t Position()const{return value;}};
struct Model;
struct Ranges{Model *owner;size_t count=1;bool rectangular=false;size_t Count()const{return count;}bool IsRectangular()const{return rectangular;}void DropAdditionalRanges();};
struct Document{ptrdiff_t Length()const{return 541;}ptrdiff_t SciLineFromPosition(ptrdiff_t position)const{return position/11;}ptrdiff_t LineStart(ptrdiff_t line)const{return line*11;}};
struct KeyMap{Message message=Message::LineDown;Message Find(Keys,KeyMod)const{return message;}};
struct Event{int operation;ptrdiff_t a,b;int zoom,sticky;size_t count;bool over,rectangular;bool operator==(const Event &v)const{return std::tie(operation,a,b,zoom,sticky,count,over,rectangular)==std::tie(v.operation,v.a,v.b,v.zoom,v.sticky,v.count,v.over,v.rectangular);}};
struct Model {
 enum class CaseMapping{same,upper,lower};
 Document document,*pdoc=&document;Ranges sel{this};KeyMap kmap;
 struct View{int zoomLevel=0;}vs;
 ptrdiff_t topLine=15;bool inOverstrike=false;
 CaretSticky caretSticky=CaretSticky::Off;
 int mutate=0,throwAt=-1;std::vector<Event> events;
 void Hit(int operation,ptrdiff_t a=0,ptrdiff_t b=0){
  events.push_back({operation,a,b,vs.zoomLevel,static_cast<int>(caretSticky),sel.count,inOverstrike,sel.rectangular});
  if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected editor callback failure");
  if(mutate){caretSticky=static_cast<CaretSticky>((operation+mutate)%3);sel.count=(operation+mutate)%4;sel.rectangular=(operation+mutate)%2;}
 }
 TestPosition SelectionStart()const{return {29};}TestPosition SelectionEnd()const{return {96};}
 ptrdiff_t MaxScrollPos()const{return 111;}
 void CursorUpOrDown(int a,Selection::SelTypes b){Hit(0,a,static_cast<int>(b));}
 void ParaUpOrDown(int a,Selection::SelTypes b){Hit(1,a,static_cast<int>(b));}
 void MoveCaretInsideView(bool a){Hit(3,a);}
 int HorizontalMove(Message a){Hit(4,static_cast<int>(a));return 17;}
 void MovePositionTo(ptrdiff_t a,Selection::SelTypes b=Selection::SelTypes::none){Hit(5,a,static_cast<int>(b));}
 void SetLastXChosen(){Hit(6);}
 void PageMove(int a,Selection::SelTypes b=Selection::SelTypes::none,bool c=false){Hit(8,a,static_cast<int>(b)|(c?4:0));}
 void ContainerNeedsUpdate(Update){Hit(11);}
 void ShowCaretAtCurrentPosition(){Hit(12);}
 void SetIdle(bool a){Hit(13,a);}
 void CancelModes(){Hit(14);}
 void InvalidateWholeSelection(){Hit(17);}
 void DelCharBack(bool a){Hit(19,a);}
 void EnsureCaretVisible(){Hit(21);}
 void Indent(bool a,bool b){Hit(22,a,b);}
 void NewLine(){Hit(23);}
 void AddChar(char a){Hit(24,a);}
 void InvalidateStyleRedraw(){Hit(27);}
 void NotifyZoom(){Hit(28);}
 int DelWordOrLine(Message a){Hit(29,static_cast<int>(a));return -19;}
 void CopyRangeToClipboard(ptrdiff_t a,ptrdiff_t b){Hit(33,a,b);}
 void SetSelection(ptrdiff_t a,ptrdiff_t b){Hit(34,a,b);}
 void Cut(){Hit(35);}
 void LineDelete(){Hit(36);}
 void LineTranspose(){Hit(37);}
 void LineReverse(){Hit(38);}
 void Duplicate(bool a){Hit(39,a);}
 void ChangeCaseOfSelection(CaseMapping a){Hit(40,static_cast<int>(a));}
 void ScrollTo(ptrdiff_t a){Hit(42,a);topLine=a;}
 void DwellEnd(bool a){Hit(44,a);}
 intptr_t WndProc(Message a,uintptr_t, intptr_t){Hit(46,static_cast<int>(a));return 0x10000007B;}
 int KeyDefault(Keys a,KeyMod b){Hit(47,static_cast<int>(a),static_cast<int>(b));return -57;}
};
void Ranges::DropAdditionalRanges(){owner->Hit(18);count=1;}
struct OriginalEditor:Model{int KeyCommand(Message);int KeyDownWithModifiers(Keys,KeyMod,bool *);};
struct OwnedEditor:Model{int KeyCommand(Message);int KeyDownWithModifiers(Keys,KeyMod,bool *);};
#define Editor OriginalEditor
#include "notex_reference_editor_key_command.inc"
#include "notex_reference_editor_key_down.inc"
#undef Editor
#define Editor OwnedEditor
int Editor::KeyCommand(Message iMessage){
#include "notex_editor_commands_key_command.inc"
}
int Editor::KeyDownWithModifiers(Keys key,KeyMod modifiers,bool *consumed){
#include "notex_editor_commands_key_down.inc"
}
#undef Editor
bool Same(const Model &a,const Model &b){return a.events==b.events&&a.vs.zoomLevel==b.vs.zoomLevel&&a.caretSticky==b.caretSticky&&a.sel.count==b.sel.count&&a.sel.rectangular==b.sel.rectangular&&a.inOverstrike==b.inOverstrike&&a.topLine==b.topLine;}
bool Commands(){
 size_t cases=0;
 for(int message=2000;message<=3000;++message)for(int state=0;state<72;++state)for(int throwAt:{-1,1,2,3,4,5}){
  OriginalEditor a;OwnedEditor b;
  for(Model *model:{static_cast<Model *>(&a),static_cast<Model *>(&b)}){model->vs.zoomLevel=std::array{-11,-10,-9,0,59,60,61}[state%7];model->caretSticky=static_cast<CaretSticky>(state%3);model->sel.count=state%4;model->sel.rectangular=state%2;model->mutate=state%3;model->inOverstrike=state%2;model->throwAt=throwAt;}
  int expected=0,actual=0;bool failedA=false,failedB=false;
  try{expected=a.KeyCommand(static_cast<Message>(message));}catch(...){failedA=true;}
  try{actual=b.KeyCommand(static_cast<Message>(message));}catch(...){failedB=true;}
  if(expected!=actual||failedA!=failedB||!Same(a,b)){std::fprintf(stderr,"editor command mismatch message=%d state=%d throw=%d result=%d/%d failed=%d/%d events=%zu/%zu\n",message,state,throwAt,expected,actual,failedA,failedB,a.events.size(),b.events.size());return false;}++cases;
 }
 std::printf("PASS editor command routing: %zu command/state/reentrancy/exception cases\n",cases);return true;
}
bool InputKeys(){
 for(int message:{0,2300,2456})for(int key:{0,65,0xffff,-1})for(int modifiers:{0,1,7,-1})for(int throwAt:{-1,1,2})for(bool nullConsumed:{false,true}){
  OriginalEditor a;OwnedEditor b;a.kmap.message=b.kmap.message=static_cast<Message>(message);a.throwAt=b.throwAt=throwAt;bool x=true,y=true;int expected=0,actual=0;bool failA=false,failB=false;
  try{expected=a.KeyDownWithModifiers(static_cast<Keys>(key),static_cast<KeyMod>(modifiers),nullConsumed?nullptr:&x);}catch(...){failA=true;}
  try{actual=b.KeyDownWithModifiers(static_cast<Keys>(key),static_cast<KeyMod>(modifiers),nullConsumed?nullptr:&y);}catch(...){failB=true;}
  if(expected!=actual||x!=y||failA!=failB||!Same(a,b)){std::fprintf(stderr,"editor key input mismatch\n");return false;}
 }
 std::puts("PASS editor key input: consumed/null pointer, key maps, WndProc truncation, exceptions");return true;
}
}
extern "C" bool notex_compare_editor_commands_reference(){return NotexEditorCommandsReference::Commands()&&NotexEditorCommandsReference::InputKeys();}
