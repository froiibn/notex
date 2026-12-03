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
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_indent_ffi.h"
namespace NotexEditorIndentReference{
using namespace Scintilla;using Selection=Scintilla::Internal::Selection;using SelectionPosition=Scintilla::Internal::SelectionPosition;
struct SelectionRange{SelectionPosition caret,anchor;SelectionRange()=default;explicit SelectionRange(Sci::Position p):caret(p),anchor(p){}SelectionRange(Sci::Position p,Sci::Position a):caret(p),anchor(a){}SelectionRange(SelectionPosition p,SelectionPosition a):caret(p),anchor(a){}SelectionPosition Start()const{return anchor<caret?anchor:caret;}Sci::Position Length()const{return std::abs(caret.Position()-anchor.Position());}bool operator==(const SelectionRange&r)const{return caret==r.caret&&anchor==r.anchor;}};
struct Model;
struct Ranges{std::array<SelectionRange,3>ranges;size_t count=3;Selection::SelTypes selType=Selection::SelTypes::stream;bool IsRectangular()const{return selType==Selection::SelTypes::rectangle||selType==Selection::SelTypes::thin;}size_t Count()const{return count;}SelectionRange&Range(size_t r){return ranges[r];}};
struct Document{Model*owner;bool tabIndents=true,useTabs=false,readonly=false;int tabInChars=4,step=4;std::array<int,32>indentation{};std::string inserted;Sci::Line SciLineFromPosition(Sci::Position);int IndentSize();bool DeleteChars(Sci::Position,Sci::Position);int GetLineIndentation(Sci::Line);Sci::Position GetColumn(Sci::Position);Sci::Position SetLineIndentation(Sci::Line,int);Sci::Position InsertString(Sci::Position,std::string_view);Sci::Position LineStart(Sci::Line);void Indent(bool,Sci::Line,Sci::Line);};
struct UndoGroup{Document*doc;explicit UndoGroup(Document*);UndoGroup(const UndoGroup&)=delete;~UndoGroup();};
struct Event{int op;Sci::Position a,b,c;int type;bool operator==(const Event&v)const{return std::tie(op,a,b,c,type)==std::tie(v.op,v.a,v.b,v.c,v.type);}};
struct Model{
 Ranges sel;Document document{this},*pdoc=&document;int throwAt=-1;std::vector<Event>events;
 void Record(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position c=0){events.push_back({op,a,b,c,static_cast<int>(sel.selType)});}
 void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position c=0){Record(op,a,b,c);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected indentation operation");}
 void Shift(Sci::Position start,Sci::Position delta){for(auto&range:sel.ranges)for(SelectionPosition*p:{&range.caret,&range.anchor})if(p->Position()>=start)p->Add(delta);}
 void ThinRectangularRange(){Hit(18);if(sel.IsRectangular())sel.selType=Selection::SelTypes::thin;}
 void ContainerNeedsUpdate(Update){Hit(19);}
};
Sci::Line Document::SciLineFromPosition(Sci::Position p){owner->Hit(6,p);return std::max<Sci::Position>(0,p)/10;}
int Document::IndentSize(){owner->Hit(7);return step;}
bool Document::DeleteChars(Sci::Position p,Sci::Position count){owner->Hit(8,p,count);if(readonly)return false;owner->Shift(p+count,-count);return true;}
int Document::GetLineIndentation(Sci::Line line){owner->Hit(9,line);return indentation[static_cast<size_t>(line)%indentation.size()];}
Sci::Position Document::GetColumn(Sci::Position p){owner->Hit(10,p);return std::max<Sci::Position>(0,p)%10;}
Sci::Position Document::SetLineIndentation(Sci::Line line,int value){owner->Hit(12,line,value);auto&current=indentation[static_cast<size_t>(line)%indentation.size()];if(!readonly){const int next=std::clamp(value,0,9);owner->Shift(line*10+current,next-current);current=next;}return line*10+current;}
Sci::Position Document::InsertString(Sci::Position position,std::string_view text){owner->Hit(13,position,text.size(),text.empty()?0:static_cast<unsigned char>(text.front()));if(readonly)return 0;inserted.append(text);owner->Shift(position,text.size());return text.size();}
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(16,line);return line*10;}
void Document::Indent(bool forwards,Sci::Line bottom,Sci::Line top){owner->Hit(17,bottom,top,forwards);if(!readonly)for(Sci::Line line=top;line<=bottom;++line){auto&value=indentation[static_cast<size_t>(line)%indentation.size()];value=std::clamp(value+(forwards?step:-step),0,9);}}
UndoGroup::UndoGroup(Document*value):doc(value){doc->owner->Record(0);}
UndoGroup::~UndoGroup(){doc->owner->Record(21);}
struct OriginalEditor:Model{void Indent(bool,bool);};struct OwnedEditor:Model{void Indent(bool,bool);};
#define Editor OriginalEditor
#include "notex_reference_editor_indent.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::Indent(bool forwards,bool lineIndent){
#include "notex_editor_indent_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<200;++seed)for(int throwAt:{-1,1,2,3,4,5,6,7,8,9,10,11,12})for(bool forwards:{false,true})for(bool lineIndent:{false,true}){
 OriginalEditor a;OwnedEditor b;for(Model*model:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){model->sel.count=1+seed%3;model->sel.selType=static_cast<Selection::SelTypes>(seed%5);model->throwAt=throwAt;model->document.readonly=seed%7==0;model->document.useTabs=seed%3==0;model->document.tabIndents=seed%4!=0;model->document.tabInChars=1+seed%8;model->document.step=1+seed%5;for(size_t line=0;line<model->document.indentation.size();++line)model->document.indentation[line]=(seed+static_cast<int>(line))%8;for(size_t r=0;r<3;++r){const auto caret=(seed*3+r*7)%80,anchor=seed%2?caret:(seed*5+r*11)%80;model->sel.ranges[r]=SelectionRange(SelectionPosition(caret,seed%3),SelectionPosition(anchor,(seed/2)%3));}}
 bool failA=false,failB=false;try{a.Indent(forwards,lineIndent);}catch(...){failA=true;}try{b.Indent(forwards,lineIndent);}catch(...){failB=true;}
 if(failA!=failB||a.events!=b.events||a.sel.ranges!=b.sel.ranges||a.sel.selType!=b.sel.selType||a.document.indentation!=b.document.indentation||a.document.inserted!=b.document.inserted){std::fprintf(stderr,"indent mismatch seed=%d throw=%d forwards=%d lineIndent=%d failures=%d/%d events=%zu/%zu\n",seed,throwAt,forwards,lineIndent,failA,failB,a.events.size(),b.events.size());for(const auto&e:a.events)std::fprintf(stderr," A %d %lld %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b),static_cast<long long>(e.c));for(const auto&e:b.events)std::fprintf(stderr," B %d %lld %lld %lld\n",e.op,static_cast<long long>(e.a),static_cast<long long>(e.b),static_cast<long long>(e.c));return false;}++cases;
 }std::printf("PASS editor indentation: %zu tabs/spaces/multiline/rectangle/readonly/watcher/undo/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_indent_reference(){return NotexEditorIndentReference::Compare();}
