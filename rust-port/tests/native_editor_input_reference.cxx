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
#include "notex_editor_input_ffi.h"
namespace NotexEditorInputReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
sptr_t SPtrFromPtr(const void*p){return reinterpret_cast<sptr_t>(p);}
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(SelectionPosition p):caret(p),anchor(p){}explicit SelectionRange(Sci::Position p):SelectionRange(SelectionPosition(p)){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}SelectionPosition Start()const{return anchor<caret?anchor:caret;}Sci::Position Length()const{return std::abs(caret.Position()-anchor.Position());}bool Empty()const{return caret==anchor;}void ClearVirtualSpace(){caret.SetVirtualSpace(0);anchor.SetVirtualSpace(0);}void MinimizeVirtualSpace(){if(caret.Position()==anchor.Position()){const auto value=std::min(caret.VirtualSpace(),anchor.VirtualSpace());caret.SetVirtualSpace(value);anchor.SetVirtualSpace(value);}}bool BackSpaceVirtual(){const auto value=caret.VirtualSpace();if(value){caret.SetVirtualSpace(value-1);anchor.SetVirtualSpace(value-1);}return value!=0;}bool operator==(const SelectionRange&r)const{return caret==r.caret&&anchor==r.anchor;}};
struct Model;
struct Ranges{Model*owner;std::array<SelectionRange,3>ranges;size_t count=3,main=0;bool rectangular=false;SelectionRange&Range(size_t r){return ranges[r];}SelectionRange&RangeMain(){return ranges[main];}size_t Count()const{return count;}bool IsRectangular()const{return rectangular;}bool Empty()const{for(size_t r=0;r<count;++r)if(!ranges[r].Empty())return false;return true;}Sci::Position MainCaret(){return RangeMain().caret.Position();}SelectionPosition Start()const{auto start=ranges[0].Start();for(size_t r=1;r<count;++r)if(ranges[r].Start()<start)start=ranges[r].Start();return start;}void DropAdditionalRanges();void RemoveDuplicates();void Clear();};
struct Document{Model*owner;std::string text="abc def ghi\r\nxyz";std::string_view eol="\r\n";bool readOnly=false;Sci::Position Length()const;bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,std::string_view);bool IsReadOnly()const;bool IsPositionInLineEnd(Sci::Position)const;void DelChar(Sci::Position);Sci::Position BackSpace(Sci::Position,bool);std::string_view EOLString()const;void AnnotationClearAll();void EOLAnnotationClearAll();void MarginClearAll();};
struct UndoGroup{Document*doc;bool needed;explicit UndoGroup(Document*,bool=true);UndoGroup(const UndoGroup&)=delete;~UndoGroup();};
struct View{Model*owner;void ClearAllTabstops();};struct Contraction{Model*owner;void Clear();};
struct Event{int op;Sci::Position a,b;size_t count,main;Sci::Position caret,anchor;bool macro;bool operator==(const Event&v)const{return std::tie(op,a,b,count,main,caret,anchor,macro)==std::tie(v.op,v.a,v.b,v.count,v.main,v.caret,v.anchor,v.macro);}};
struct Model{
 Document document{this},*pdoc=&document;Ranges sel{this};View view{this};Contraction contraction{this},*pcs=&contraction;
 bool additionalSelectionTyping=true,inOverstrike=false,recordingMacro=true,protect=false;MultiPaste multiPasteMode=MultiPaste::Each;int throwAt=-1,mutate=0;std::vector<Event>events;
 void Record(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,sel.count,sel.main,sel.RangeMain().caret.Position(),sel.RangeMain().anchor.Position(),recordingMacro});}
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected input operation");if(mutate&&op==48){recordingMacro=!recordingMacro;sel.count=1+mutate;sel.main=0;}if(mutate&&op==26){sel.main=0;sel.RangeMain().caret=SelectionPosition(mutate);}}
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
#define DECLARE_METHODS void NewLine();void FilterSelections();void ClearSelectionRange(SelectionRange&);void ClearSelection(bool=false);void ClearAll();void Clear();void DelCharBack(bool);void ClearBeforeTentativeStart();void InsertPaste(std::string_view);
struct OriginalEditor:Model{DECLARE_METHODS};struct OwnedEditor:Model{DECLARE_METHODS};
#undef DECLARE_METHODS
#define Editor OriginalEditor
#include "notex_reference_editor_new_line.inc"
#include "notex_reference_editor_filter_selections.inc"
#include "notex_reference_editor_clear_selection_range.inc"
#include "notex_reference_editor_clear_selections.inc"
#include "notex_reference_editor_clear_all.inc"
#include "notex_reference_editor_clear.inc"
#include "notex_reference_editor_delete_back.inc"
#include "notex_reference_editor_tentative_clear.inc"
#include "notex_reference_editor_insert_paste.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::NewLine(){
#include "notex_editor_new_line_body.inc"
}
void Editor::FilterSelections(){
#include "notex_editor_filter_selections_body.inc"
}
void Editor::ClearSelectionRange(SelectionRange&range){
#include "notex_editor_clear_selection_range_body.inc"
}
void Editor::ClearSelection(bool retainMultipleSelections){
#include "notex_editor_clear_selections_body.inc"
}
void Editor::ClearAll(){
#include "notex_editor_clear_all_body.inc"
}
void Editor::Clear(){
#include "notex_editor_clear_body.inc"
}
void Editor::DelCharBack(bool allowLineStartDeletion){
#include "notex_editor_delete_back_body.inc"
}
void Editor::ClearBeforeTentativeStart(){
#include "notex_editor_tentative_clear_body.inc"
}
void Editor::InsertPaste(std::string_view text){
#include "notex_editor_insert_paste_body.inc"
}
#undef Editor
void Initialise(Model&editor,int seed,int throwAt){editor.sel.count=1+seed%3;editor.sel.main=seed%editor.sel.count;editor.sel.rectangular=seed%5==0;editor.additionalSelectionTyping=seed%3!=0;editor.inOverstrike=seed%2;editor.recordingMacro=seed%2;editor.protect=seed%3==0;editor.multiPasteMode=static_cast<MultiPaste>(seed%2);editor.throwAt=throwAt;editor.mutate=seed%3;editor.document.readOnly=seed%7==0;editor.document.eol=seed%3==0?"\r\n":seed%3==1?"\n":"\r";for(size_t r=0;r<3;++r){const Sci::Position caret=(seed+r*3)%12,anchor=seed%2?caret:(seed+r*5)%12;editor.sel.ranges[r]=SelectionRange(SelectionPosition(caret,seed%3),SelectionPosition(anchor,(seed/3)%3));if(seed%4==0)editor.sel.ranges[r].anchor=editor.sel.ranges[r].caret;}}
template<class T>void Run(T&editor,int kind,bool flag){switch(kind){case 0:editor.NewLine();break;case 1:editor.FilterSelections();break;case 2:editor.ClearSelectionRange(editor.sel.Range(editor.sel.main));break;case 3:editor.ClearSelection(flag);break;case 4:editor.ClearAll();break;case 5:editor.Clear();break;case 6:editor.DelCharBack(flag);break;case 7:editor.ClearBeforeTentativeStart();break;case 8:editor.InsertPaste(std::string_view("a\0b",3));break;}}
bool Compare(){size_t cases=0;for(int kind=0;kind<9;++kind)for(int seed=0;seed<72;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8,9,10,11,12})for(bool flag:{false,true}){
 OriginalEditor a;OwnedEditor b;Initialise(a,seed,throwAt);Initialise(b,seed,throwAt);bool failA=false,failB=false;try{Run(a,kind,flag);}catch(...){failA=true;}try{Run(b,kind,flag);}catch(...){failB=true;}
 if(failA!=failB||a.events!=b.events||a.sel.ranges!=b.sel.ranges||a.sel.count!=b.sel.count||a.sel.main!=b.sel.main||a.sel.rectangular!=b.sel.rectangular||a.document.text!=b.document.text||a.recordingMacro!=b.recordingMacro){std::fprintf(stderr,"input mismatch kind=%d seed=%d throw=%d flag=%d failures=%d/%d events=%zu/%zu\n",kind,seed,throwAt,flag,failA,failB,a.events.size(),b.events.size());for(const auto&e:a.events)std::fprintf(stderr," A %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));for(const auto&e:b.events)std::fprintf(stderr," B %d %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b));return false;}++cases;
 }std::printf("PASS editor input: %zu newline/paste/delete/clear/readonly/VS/undo/notifications/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_input_reference(){return NotexEditorInputReference::Compare();}
