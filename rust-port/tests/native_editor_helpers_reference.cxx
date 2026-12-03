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
#include "notex_editor_helpers_ffi.h"
namespace NotexEditorHelpersReference{
using namespace Scintilla;using Scintilla::Internal::Selection;using Scintilla::Internal::SelectionPosition;using Scintilla::Internal::SelectionRange;
enum class UndoRedo{undo,redo};struct SelectionWithScroll{std::string selection;Sci::Line topLine=0;};
struct Model;struct History{Model*owner;SelectionWithScroll SelectionFromStack(int,UndoRedo);};
struct Style{bool protect=false;bool IsProtected()const noexcept{return protect;}};
struct ViewStyle{std::array<Style,16>styles;bool active=false;bool ProtectionActive()const{return active;}};
struct Document{Model*owner;int seed=0;bool readonly=false;Sci::Position size=80;int StyleIndexAt(Sci::Position);Sci::Line SciLineFromPosition(Sci::Position);Sci::Position GetLineIndentPosition(Sci::Line);int GetLineIndentation(Sci::Line);Sci::Position SetLineIndentation(Sci::Line,int);Sci::Position InsertString(Sci::Position,std::string_view);Sci::Position Length();int UndoCurrent();};
struct Model{
Selection sel;ViewStyle vs;Document document{this},*pdoc=&document;UndoSelectionHistoryOption undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(0);std::unique_ptr<History>modelState;std::string saved;int seed=0,throwAt=-1;std::vector<std::tuple<int,Sci::Position,Sci::Position>>events;
void Record(int op,Sci::Position a=0,Sci::Position b=0){events.emplace_back(op,a,b);}
void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected helper failure");}
void Shift(Sci::Position at,Sci::Position delta){for(size_t i=0;i<sel.Count();++i)for(SelectionPosition*p:{&sel.Range(i).caret,&sel.Range(i).anchor})if(p->Position()>=at)p->Add(delta);}
void SetRectangularRange(){Hit(32);if(sel.IsRectangular()){const auto range=sel.Rectangular();sel.SetSelection(range);sel.AddSelectionWithoutTrim(SelectionRange(range.End()));}}
void Redraw(){Hit(33);}
void EnsureModelState(){Hit(40);if(seed%4!=0&&!modelState)modelState=std::make_unique<History>(History{this});}
void ScrollTo(Sci::Line line){Hit(46,line);if(seed%7==0)undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(0);}
void SetEmptySelection(Sci::Position p){Hit(53,p);sel.SetSelection(SelectionRange(p));}
void EnsureCaretVisible(){Hit(54);}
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
struct OriginalEditor:Model{bool RangeContainsProtected(Sci::Position,Sci::Position)const noexcept;bool RangeContainsProtected(const SelectionRange&)const noexcept;bool SelectionContainsProtected()const noexcept;SelectionPosition RealizeVirtualSpace(const SelectionPosition&);void SetSelectionFromSerialized(const char*);void RestoreSelection(Sci::Position,UndoRedo);};
struct OwnedEditor:Model{bool RangeContainsProtected(Sci::Position,Sci::Position)const noexcept;bool RangeContainsProtected(const SelectionRange&)const noexcept;bool SelectionContainsProtected()const noexcept;SelectionPosition RealizeVirtualSpace(const SelectionPosition&);void SetSelectionFromSerialized(const char*);void RestoreSelection(Sci::Position,UndoRedo);};
#define Editor OriginalEditor
#include "notex_reference_editor_helpers_protected.inc"
#include "notex_reference_editor_helpers_protected_range.inc"
#include "notex_reference_editor_helpers_protected_selection.inc"
#include "notex_reference_editor_helpers_realize.inc"
#include "notex_reference_editor_helpers_serialized.inc"
#include "notex_reference_editor_helpers_restore.inc"
#undef Editor
#define Editor OwnedEditor
bool Editor::RangeContainsProtected(Sci::Position start,Sci::Position end)const noexcept{
#include "notex_editor_helpers_protected_body.inc"
}
bool Editor::RangeContainsProtected(const SelectionRange&range)const noexcept{
#include "notex_editor_helpers_protected_range_body.inc"
}
bool Editor::SelectionContainsProtected()const noexcept{
#include "notex_editor_helpers_protected_selection_body.inc"
}
SelectionPosition Editor::RealizeVirtualSpace(const SelectionPosition&position){
#include "notex_editor_helpers_realize_body.inc"
}
void Editor::SetSelectionFromSerialized(const char*serialized){
#include "notex_editor_helpers_serialized_body.inc"
}
void Editor::RestoreSelection(Sci::Position newPos,UndoRedo history){
#include "notex_editor_helpers_restore_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<400;++seed)for(int kind=0;kind<8;++kind)for(int fail=-1;fail<28;++fail){OriginalEditor a;OwnedEditor b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->seed=seed;m->document.seed=seed;m->document.readonly=seed%11==0;m->throwAt=kind<3?-1:fail;m->vs.active=seed%3!=0;for(size_t i=0;i<m->vs.styles.size();++i)m->vs.styles[i].protect=(i+seed)%5==0;const SelectionPosition p(seed%70,seed%5);m->sel.SetSelection(SelectionRange(p,SelectionPosition((seed*3)%70,(seed/2)%5)));m->sel.AddSelectionWithoutTrim(SelectionRange(SelectionPosition((seed+10)%70),SelectionPosition((seed+22)%70)));m->sel.Rectangular()=m->sel.RangeMain();m->sel.selType=static_cast<Selection::SelTypes>(seed%5);m->sel.SetMain(seed%2);m->saved=seed%6==0?"":m->sel.ToString();m->undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(seed%4);if(seed%3==0)m->modelState=std::make_unique<History>(History{m});}
SelectionPosition pa,pb;bool va=false,vb=false,fa=false,fb=false;auto run=[&](auto&e,SelectionPosition&position,bool&value){switch(kind){case 0:value=e.RangeContainsProtected(seed%50,(seed*7)%80);break;case 1:value=e.RangeContainsProtected(e.sel.RangeMain());break;case 2:value=e.SelectionContainsProtected();break;case 3:{const SelectionPosition local(seed%70,seed%5);position=e.RealizeVirtualSpace(local);break;}case 4:position=e.RealizeVirtualSpace(e.sel.RangeMain().caret);break;case 5:e.SetSelectionFromSerialized(seed%7==0?nullptr:(e.saved.empty()?"0":e.saved.c_str()));break;default:e.RestoreSelection(seed%3==0?-1:seed%80,kind==6?UndoRedo::undo:UndoRedo::redo);break;}};
try{run(a,pa,va);}catch(...){fa=true;}try{run(b,pb,vb);}catch(...){fb=true;}
if(fa!=fb||pa!=pb||va!=vb||a.events!=b.events||a.sel.ToString()!=b.sel.ToString()||a.document.size!=b.document.size||a.undoSelectionHistoryOption!=b.undoSelectionHistoryOption||static_cast<bool>(a.modelState)!=static_cast<bool>(b.modelState)){std::fprintf(stderr,"editor helper mismatch seed=%d kind=%d fail=%d throws=%d/%d pos=%lld/%lld selection=%s/%s events=%zu/%zu\n",seed,kind,fail,fa,fb,static_cast<long long>(pa.Position()),static_cast<long long>(pb.Position()),a.sel.ToString().c_str(),b.sel.ToString().c_str(),a.events.size(),b.events.size());for(const auto&[op,x,y]:a.events)std::fprintf(stderr," A %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(const auto&[op,x,y]:b.events)std::fprintf(stderr," B %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;
}std::printf("PASS editor helpers: %zu protection/virtual-space-alias/serialized/history/rectangle/readonly/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_helpers_reference(){return NotexEditorHelpersReference::Compare();}
