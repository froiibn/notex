#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_history_ffi.h"
namespace NotexEditorHistoryReference{
using namespace Scintilla;using Scintilla::Internal::Selection;using Scintilla::Internal::SelectionPosition;using Scintilla::Internal::SelectionRange;
enum class UndoRedo{undo,redo};struct SelectionWithScroll{std::string selection;Sci::Line topLine=0;};
struct Model;struct History{Model*owner;SelectionWithScroll SelectionFromStack(int,UndoRedo);void RememberSelectionForUndo(int,const Selection&);void RememberSelectionOntoStack(int,Sci::Line);void RememberSelectionForRedoOntoStack(int,const Selection&,Sci::Line);};
struct Style{bool protect=false;bool IsProtected()const noexcept{return protect;}};
struct ViewStyle{std::array<Style,16>styles;bool active=false;bool ProtectionActive()const{return active;}};
struct Document{Model*owner;bool AfterUndoSequenceStart();int UndoSequenceDepth();bool CanUndo();bool CanRedo();bool IsReadOnly();void Undo();void Redo();Sci::Line LinesTotal();Sci::Position LineStart(Sci::Line);int seed=0;bool readonly=false;Sci::Position size=80;int StyleIndexAt(Sci::Position);Sci::Line SciLineFromPosition(Sci::Position);Sci::Position GetLineIndentPosition(Sci::Line);int GetLineIndentation(Sci::Line);Sci::Position SetLineIndentation(Sci::Line,int);Sci::Position InsertString(Sci::Position,std::string_view);Sci::Position Length();int UndoCurrent();};
struct Model{
Selection sel;ViewStyle vs;Document document{this},*pdoc=&document;UndoSelectionHistoryOption undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(0);std::unique_ptr<History>modelState;std::string saved;bool needRedoRemembered=false;Sci::Line topLine=0;int edits=0;std::vector<std::tuple<int,int,Sci::Line,std::string>>historyWrites;int seed=0,throwAt=-1;std::vector<std::tuple<int,Sci::Position,Sci::Position>>events;
void Record(int op,Sci::Position a=0,Sci::Position b=0){events.emplace_back(op,a,b);}
void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected helper failure");}
void Shift(Sci::Position at,Sci::Position delta){for(size_t i=0;i<sel.Count();++i)for(SelectionPosition*p:{&sel.Range(i).caret,&sel.Range(i).anchor})if(p->Position()>=at)p->Add(delta);}
void SetRectangularRange(){Hit(32);if(sel.IsRectangular()){const auto range=sel.Rectangular();sel.SetSelection(range);sel.AddSelectionWithoutTrim(SelectionRange(range.End()));}}
void Redraw(){Hit(33);}
void EnsureModelState(){Hit(40);if(seed%4!=0&&!modelState)modelState=std::make_unique<History>(History{this});}
void ScrollTo(Sci::Line line){Hit(46,line);if(seed%7==0)undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(0);}
void SetEmptySelection(Sci::Position p){Hit(53,p);sel.SetSelection(SelectionRange(p));}
void EnsureCaretVisible(){Hit(25);}
void SetSelection(Sci::Position p,Sci::Position a){Hit(19,p,a);sel.SetSelection(SelectionRange(p,a));}
void InvalidateCaret(){Hit(11);}
bool SelectionContainsProtected(){Hit(16);return seed%3==0;}
void ShowCaretAtCurrentPosition(){Hit(24);}

};
int Document::StyleIndexAt(Sci::Position p){owner->Record(1,p);return static_cast<unsigned long long>(p)%16;}
Sci::Line Document::SciLineFromPosition(Sci::Position p){owner->Hit(21,p);return p/10;}
Sci::Position Document::GetLineIndentPosition(Sci::Line line){owner->Hit(22,line);return line*10+seed%4;}
int Document::GetLineIndentation(Sci::Line line){owner->Hit(23,line);return (line+seed)%5;}
Sci::Position Document::SetLineIndentation(Sci::Line line,int value){owner->Hit(24,line,value);if(!readonly){owner->Shift(line*10,value);size+=value;}return line*10+value;}
Sci::Position Document::InsertString(Sci::Position at,std::string_view value){owner->Hit(25,at,value.size());if(readonly)return 0;owner->Shift(at,value.size());size+=value.size();return value.size();}
Sci::Position Document::Length(){owner->Hit(31);return size;}
int Document::UndoCurrent(){owner->Hit(43);return seed%9;}
SelectionWithScroll History::SelectionFromStack(int index,UndoRedo history){owner->Hit(44,index,static_cast<int>(history));return SelectionWithScroll{owner->saved,owner->seed%9};}

bool Document::AfterUndoSequenceStart(){owner->Hit(4);return seed%3==0;}
int Document::UndoSequenceDepth(){owner->Hit(7);return seed%4;}
bool Document::CanUndo(){owner->Hit(10);return seed%3!=0;}
bool Document::CanRedo(){owner->Hit(13);return seed%4!=0;}
bool Document::IsReadOnly(){owner->Hit(15);return readonly;}
void Document::Undo(){owner->Hit(12);if(!readonly)--owner->edits;}
void Document::Redo(){owner->Hit(14);if(!readonly)++owner->edits;}
Sci::Line Document::LinesTotal(){owner->Hit(21);return seed%7+1;}
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(22,line);return line*10;}
void History::RememberSelectionForUndo(int index,const Selection&sel){owner->Hit(2,index);owner->historyWrites.emplace_back(2,index,0,sel.ToString());owner->needRedoRemembered=false;}
void History::RememberSelectionOntoStack(int index,Sci::Line line){owner->Hit(5,index,line);owner->historyWrites.emplace_back(5,index,line,"");}
void History::RememberSelectionForRedoOntoStack(int index,const Selection&sel,Sci::Line line){owner->Hit(8,index,line);owner->historyWrites.emplace_back(8,index,line,sel.ToString());owner->needRedoRemembered=true;}
struct OriginalEditor:Model{void RememberSelectionForUndo(int);void RememberSelectionOntoStack(int);void RememberCurrentSelectionForRedoOntoStack();void Undo();void Redo();bool CanPaste();void SelectAll();void GoToLine(Sci::Line);void TrimAndSetSelection(Sci::Position,Sci::Position);};
struct OwnedEditor:Model{void RememberSelectionForUndo(int);void RememberSelectionOntoStack(int);void RememberCurrentSelectionForRedoOntoStack();void Undo();void Redo();bool CanPaste();void SelectAll();void GoToLine(Sci::Line);void TrimAndSetSelection(Sci::Position,Sci::Position);};
#define Editor OriginalEditor
#include "notex_reference_editor_history_remember_undo.inc"
#include "notex_reference_editor_history_remember_stack.inc"
#include "notex_reference_editor_history_remember_redo.inc"
#include "notex_reference_editor_history_undo.inc"
#include "notex_reference_editor_history_redo.inc"
#include "notex_reference_editor_history_can_paste.inc"
#include "notex_reference_editor_history_select_all.inc"
#include "notex_reference_editor_history_go_line.inc"
#include "notex_reference_editor_history_trim.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::RememberSelectionForUndo(int index){
#include "notex_editor_history_remember_undo_body.inc"
}
void Editor::RememberSelectionOntoStack(int index){
#include "notex_editor_history_remember_stack_body.inc"
}
void Editor::RememberCurrentSelectionForRedoOntoStack(){
#include "notex_editor_history_remember_redo_body.inc"
}
void Editor::Undo(){
#include "notex_editor_history_undo_body.inc"
}
void Editor::Redo(){
#include "notex_editor_history_redo_body.inc"
}
bool Editor::CanPaste(){
#include "notex_editor_history_can_paste_body.inc"
}
void Editor::SelectAll(){
#include "notex_editor_history_select_all_body.inc"
}
void Editor::GoToLine(Sci::Line lineNo){
#include "notex_editor_history_go_line_body.inc"
}
void Editor::TrimAndSetSelection(Sci::Position currentPos_,Sci::Position anchor_){
#include "notex_editor_history_trim_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<320;++seed)for(int kind=0;kind<9;++kind)for(int fail=-1;fail<22;++fail){OriginalEditor a;OwnedEditor b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->seed=seed;m->document.seed=seed;m->document.readonly=seed%11==0;m->throwAt=fail;m->needRedoRemembered=seed%2!=0;m->topLine=seed%20;m->edits=seed%4;const SelectionPosition p(seed%70,seed%5);m->sel.SetSelection(SelectionRange(p,SelectionPosition((seed*3)%70,(seed/2)%5)));m->sel.AddSelectionWithoutTrim(SelectionRange(SelectionPosition((seed+10)%70),SelectionPosition((seed+22)%70)));m->sel.Rectangular()=m->sel.RangeMain();m->sel.selType=static_cast<Selection::SelTypes>(seed%5);m->sel.SetMain(seed%2);if(seed%3==0)m->modelState=std::make_unique<History>(History{m});}
auto run=[&](auto&e){switch(kind){case 0:e.RememberSelectionForUndo(seed%19-3);return false;case 1:e.RememberSelectionOntoStack(seed%19-3);return false;case 2:e.RememberCurrentSelectionForRedoOntoStack();return false;case 3:e.Undo();return false;case 4:e.Redo();return false;case 5:return e.CanPaste();case 6:e.SelectAll();return false;case 7:e.GoToLine(seed%15-3);return false;default:e.TrimAndSetSelection(seed%100-5,(seed*3)%100-5);return false;}};bool fa=false,fb=false,va=false,vb=false;try{va=run(a);}catch(...){fa=true;}try{vb=run(b);}catch(...){fb=true;}
if(fa!=fb||va!=vb||a.events!=b.events||a.sel.ToString()!=b.sel.ToString()||a.needRedoRemembered!=b.needRedoRemembered||a.edits!=b.edits||a.historyWrites!=b.historyWrites||static_cast<bool>(a.modelState)!=static_cast<bool>(b.modelState)){std::fprintf(stderr,"editor history mismatch seed=%d kind=%d throw=%d failures=%d/%d selection=%s/%s events=%zu/%zu\n",seed,kind,fail,fa,fb,a.sel.ToString().c_str(),b.sel.ToString().c_str(),a.events.size(),b.events.size());for(const auto&[op,x,y]:a.events)std::fprintf(stderr," A %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(const auto&[op,x,y]:b.events)std::fprintf(stderr," B %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;
}std::printf("PASS editor history: %zu undo/redo/selection-history/paste/select-all/go-line/trim/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_history_reference(){return NotexEditorHistoryReference::Compare();}
