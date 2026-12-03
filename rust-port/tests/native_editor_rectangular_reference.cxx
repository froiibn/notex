#include <algorithm>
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
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_rectangular_ffi.h"
namespace NotexEditorRectangularReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(SelectionPosition p):caret(p),anchor(p){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}void ClearVirtualSpace(){caret.SetVirtualSpace(0);anchor.SetVirtualSpace(0);}bool operator==(const SelectionRange&r)const{return caret==r.caret&&anchor==r.anchor;}};
struct Model;
struct AutoSurface{Model*owner;explicit AutoSurface(Model*);AutoSurface(const AutoSurface&)=delete;~AutoSurface();};
struct Ranges{Model*owner;std::vector<SelectionRange>ranges;SelectionRange rectangular;Selection::SelTypes selType=Selection::SelTypes::rectangle;bool IsRectangular()const{return selType==Selection::SelTypes::rectangle||selType==Selection::SelTypes::thin;}SelectionRange&Rectangular(){return rectangular;}SelectionRange&Range(size_t r){return ranges[r];}size_t Count()const{return ranges.size();}void SetSelection(SelectionRange);void AddSelectionWithoutTrim(SelectionRange);};
struct Document{Sci::Line SciLineFromPosition(Sci::Position p)const{return p/10;}};
struct Styles{};
struct View{SelectionPosition SPositionFromLineX(AutoSurface&,Model&,Sci::Line,int,Styles&);};
struct Event{int op;Sci::Position a,b;int type;bool virtualSpace;bool operator==(const Event&v)const{return std::tie(op,a,b,type,virtualSpace)==std::tie(v.op,v.a,v.b,v.type,v.virtualSpace);}};
struct Model{
 Document document,*pdoc=&document;Ranges sel{this};View view;Styles vs;VirtualSpace virtualSpaceOptions=VirtualSpace::None;int throwAt=-1,mutate=0;std::vector<Event>events;
 void Record(int op,Sci::Position a=0,Sci::Position b=0){events.push_back({op,a,b,static_cast<int>(sel.selType),FlagSet(virtualSpaceOptions,VirtualSpace::RectangularSelection)});}
 void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected rectangular callback");if(op==2&&mutate)sel.rectangular.caret.Add(mutate*10);if(op==6&&mutate)virtualSpaceOptions=static_cast<VirtualSpace>(static_cast<int>(virtualSpaceOptions)^1);}
 int XFromPosition(SelectionPosition p){Hit(2,p.Position(),p.VirtualSpace());return static_cast<int>(p.Position()%10*5+p.VirtualSpace()*3);}
};
AutoSurface::AutoSurface(Model*model):owner(model){owner->Hit(5);}
AutoSurface::~AutoSurface(){owner->Record(15);}
void Ranges::SetSelection(SelectionRange range){owner->Hit(8,range.caret.Position(),range.anchor.Position());ranges.assign(1,range);}
void Ranges::AddSelectionWithoutTrim(SelectionRange range){owner->Hit(9,range.caret.Position(),range.anchor.Position());ranges.push_back(range);}
SelectionPosition View::SPositionFromLineX(AutoSurface&,Model&editor,Sci::Line line,int x,Styles&){editor.Hit(6,line,x);return SelectionPosition(line*10+x/5,x%3);}
struct OriginalEditor:Model{void SetRectangularRange();void ThinRectangularRange();};struct OwnedEditor:Model{void SetRectangularRange();void ThinRectangularRange();};
#define Editor OriginalEditor
#include "notex_reference_editor_rectangular_range.inc"
#include "notex_reference_editor_thin_rectangular.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::SetRectangularRange(){
#include "notex_editor_rectangular_range_body.inc"
}
void Editor::ThinRectangularRange(){
#include "notex_editor_thin_rectangular_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int kind:{0,1})for(int seed=0;seed<100;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8,9,10,11,12}){
 OriginalEditor a;OwnedEditor b;
 for(Model*model:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){model->sel.selType=static_cast<Selection::SelTypes>(seed%5);model->virtualSpaceOptions=static_cast<VirtualSpace>(seed%8);model->throwAt=throwAt;model->mutate=seed%3;model->sel.rectangular=SelectionRange(SelectionPosition(seed*7%101,seed%3),SelectionPosition(seed*11%101,(seed/2)%3));for(int r=0;r<1+seed%3;++r)model->sel.ranges.emplace_back(SelectionPosition(r*10+3,2),SelectionPosition(r*10+6,1));}
 bool failA=false,failB=false;try{if(kind)a.ThinRectangularRange();else a.SetRectangularRange();}catch(...){failA=true;}try{if(kind)b.ThinRectangularRange();else b.SetRectangularRange();}catch(...){failB=true;}
 if(failA!=failB||a.events!=b.events||a.sel.ranges!=b.sel.ranges||!(a.sel.rectangular==b.sel.rectangular)||a.sel.selType!=b.sel.selType||a.virtualSpaceOptions!=b.virtualSpaceOptions){std::fprintf(stderr,"rectangular mismatch kind=%d seed=%d throw=%d failures=%d/%d events=%zu/%zu ranges=%zu/%zu\n",kind,seed,throwAt,failA,failB,a.events.size(),b.events.size(),a.sel.ranges.size(),b.sel.ranges.size());return false;}++cases;
 }std::printf("PASS editor rectangular expansion: %zu forward/reverse/thin/virtual/RAII/reentrant/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_rectangular_reference(){return NotexEditorRectangularReference::Compare();}
