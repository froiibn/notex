#include <algorithm>
#include <array>
#include <cctype>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
#include <memory>
#include <limits>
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
#include "notex_editor_clipboard_ffi.h"
namespace NotexEditorClipboardReference{
using XYPOSITION=double;using namespace Scintilla;using Scintilla::Internal::SelectionPosition;using Scintilla::Internal::SelectionRange;using Scintilla::Internal::Selection;
constexpr int StyleDefault=0;
#include "notex_reference_selection_text.inc"
enum class CaseMapping{Same,Upper,Lower,Capitalize};
struct Range{Sci::Position start=0,end=0;Range()=default;Range(Sci::Position a,Sci::Position b):start(a),end(b){}};
bool IsEOLCharacter(char c){return c=='\r'||c=='\n';}
template<class T,class...V>bool AnyOf(T v,V...values){return((v==values)||...);}
struct Point{double x=0,y=0;Point()=default;Point(double a,double b):x(a),y(b){}};
struct Model;
struct PRectangle{double width=0;double Width()const{return width;}};
struct LineLayout{Model*owner;int lines=1;Sci::Line line=0;int step=3;~LineLayout();int LineStart(int);};
struct AutoSurface{Model*owner;explicit AutoSurface(Model*);~AutoSurface();explicit operator bool()const;};
struct Style{double spaceWidth=1.0;Scintilla::CharacterSet characterSet=Scintilla::CharacterSet::Ansi;};struct ViewStyle{std::array<Style,5>styles;};
struct View{Model*owner;std::shared_ptr<LineLayout>RetrieveLineLayout(Sci::Line,Model&);void LayoutLine(Model&,AutoSurface&,const ViewStyle&,LineLayout*,int);};
struct Ranges{std::array<SelectionRange,65>ranges;Selection::SelTypes selType=Selection::SelTypes::stream;bool Empty()const{for(size_t i=0;i<count;++i)if(!ranges[i].Empty())return false;return true;}std::vector<SelectionRange>RangesCopy()const{return std::vector<SelectionRange>(ranges.begin(),ranges.begin()+count);}bool rectangular=false;SelectionRange rectangularRange;bool IsRectangular()const{return rectangular;}SelectionRange Rectangular()const{return rectangularRange;}void Clear(){count=1;rectangular=false;ranges[0]=SelectionRange(0);}void SetSelection(SelectionRange r){ranges[0]=r;}size_t count=3;size_t Count()const{return count;}SelectionRange&Range(size_t i){return ranges[i];}SelectionRange&RangeMain(){return ranges[0];}Sci::Position MainCaret(){return ranges[0].caret.Position();}void DropAdditionalRanges(){count=1;}void RemoveDuplicates(){}};
struct Document{Model*owner;int dbcsCodePage=65001;bool GetCharRange(char*,Sci::Position,Sci::Position);void CheckReadOnly();Sci::Position ClampPositionIntoDocument(Sci::Position);std::string text;bool readonly=false;Sci::Line SciLineFromPosition(Sci::Position);Sci::Position LineStart(Sci::Line);Sci::Position LineEnd(Sci::Line);bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,std::string_view);bool IsReadOnly();Sci::Position LengthNoExcept();bool IsLineEndPosition(Sci::Position);Sci::Position InsertString(Sci::Position p,const char*t,size_t n){return InsertString(p,std::string_view(t,n));}Sci::Position Length();Sci::Line LinesTotal();std::string_view EOLString();Sci::Position MovePositionOutsideChar(Sci::Position,int);Sci::Position NextWordStart(Sci::Position,int);Sci::Position NextWordEnd(Sci::Position,int);Sci::Position LineStartPosition(Sci::Position);Sci::Position LineEndPosition(Sci::Position);};
struct UndoGroup{Document*document;UndoGroup(Document*,bool=true);~UndoGroup();};
struct Model{
Ranges sel;std::weak_ptr<LineLayout>activeLayout;View view{this};ViewStyle vs;struct{SelectionPosition start,end;}targetRange;Document document{this},*pdoc=&document;bool additionalSelectionTyping=true;std::string copySeparator="|";std::tuple<std::string,int,int,bool,bool>clipboard;bool copied=false;int caretPolicies=0,throwAt=-1,reenter=0;std::vector<std::tuple<int,Sci::Position,Sci::Position>>events;
void Record(int op,Sci::Position a=0,Sci::Position b=0){events.emplace_back(op,a,b);}
void Hit(int op,Sci::Position a=0,Sci::Position b=0){Record(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected editing failure");}
void Shift(Sci::Position start,Sci::Position delta){for(auto&r:sel.ranges)for(auto*p:{&r.caret,&r.anchor})if(p->Position()>=start)p->Add(delta);if(reenter&&sel.count<4)++sel.count;if(reenter)if(auto active=activeLayout.lock())active->lines=std::max(1,active->lines-1);}
bool RangeContainsProtected(Sci::Position a,Sci::Position b){Hit(26,a,b);return a<2&&b>0&&caretPolicies%3==1;}
bool RangeContainsProtected(SelectionRange r){return RangeContainsProtected(r.Start().Position(),r.End().Position());}
std::string RangeText(Sci::Position a,Sci::Position b){Hit(22,a,b);a=std::clamp<Sci::Position>(a,0,document.text.size());b=std::clamp<Sci::Position>(b,a,document.text.size());return document.text.substr(a,b-a);}
std::string CaseMapString(std::string_view text,CaseMapping mapping){Hit(23,static_cast<int>(mapping),text.size());std::string result;for(unsigned char c:text){if(mapping==CaseMapping::Upper&&c=='q')result+="QQ";else if(mapping==CaseMapping::Lower&&c=='Q'){}else result+=mapping==CaseMapping::Upper?static_cast<char>(std::toupper(c)):static_cast<char>(std::tolower(c));}return result;}
SelectionPosition RealizeVirtualSpace(const SelectionPosition&p){Hit(9,p.Position(),p.VirtualSpace());if(!p.VirtualSpace())return p;const auto n=pdoc->InsertString(p.Position(),std::string(p.VirtualSpace(),' '));return SelectionPosition(p.Position()+n);}
void InvalidateWholeSelection(){Hit(13);}
void MovedCaret(SelectionPosition p,SelectionPosition,bool,int policy){Hit(15,p.Position(),policy);}
void SetLastXChosen(){Hit(16);}
SelectionPosition SelectionStart(){return sel.RangeMain().Start();}SelectionPosition SelectionEnd(){return sel.RangeMain().End();}Sci::Position CurrentPosition(){return sel.MainCaret();}
void SetSelection(Sci::Position a,Sci::Position b){Hit(33,a,b);sel.RangeMain()=SelectionRange(a,b);}
void ClearSelection(){Hit(34);auto range=sel.RangeMain();auto start=range.Start().Position();pdoc->DeleteChars(start,range.Length());sel.RangeMain()=SelectionRange(start);}
Point LocationFromPosition(Sci::Position p){Hit(37,p);auto clipped=std::clamp<Sci::Position>(p,0,document.text.size());return Point(p,std::count(document.text.begin(),document.text.begin()+clipped,'\n'));}
Sci::Line LineFromLocation(Point p){Hit(38,static_cast<Sci::Position>(p.x),static_cast<Sci::Position>(p.y));return static_cast<Sci::Line>(p.y);}
void GoToLine(Sci::Line line){Hit(39,line);sel.RangeMain()=SelectionRange(pdoc->LineStart(line));}
PRectangle GetTextRectangle(){Hit(51);return PRectangle{4.75+caretPolicies};}
bool SelectionContainsProtected(){Hit(71);return caretPolicies==1;}
void SetEmptySelection(SelectionPosition p){Hit(81,p.Position(),p.VirtualSpace());sel.RangeMain()=SelectionRange(p);}
int XFromPosition(SelectionPosition p){Hit(73,p.Position(),p.VirtualSpace());auto at=std::clamp<Sci::Position>(p.Position(),0,document.text.size());auto start=at;while(start>0&&document.text[start-1]!='\n')--start;return static_cast<int>((at-start+p.VirtualSpace())*1.25);}
Sci::Position PositionFromLineX(Sci::Line line,int x){Hit(76,line,x);auto start=pdoc->LineStart(line),end=pdoc->LineEnd(line);return std::min(end,start+static_cast<Sci::Position>(x/1.25));}
void CopyToClipboard(const SelectionText&text){Hit(102,text.Length());clipboard={std::string(text.AsView()),text.codePage,static_cast<int>(text.characterSet),text.rectangular,text.lineCopy};copied=true;if(reenter)document.readonly=true;}
void Copy(){Hit(66);}
void MovePositionTo(SelectionPosition p){Hit(17,p.Position());sel.RangeMain()=SelectionRange(p);}
};
Sci::Line Document::SciLineFromPosition(Sci::Position p){owner->Hit(4,p);p=std::clamp<Sci::Position>(p,0,text.size());return std::count(text.begin(),text.begin()+p,'\n');}
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(5,line);if(line<=0)return 0;for(size_t i=0;i<text.size();++i)if(text[i]=='\n'&&--line==0)return i+1;return text.size();}
Sci::Position Document::LineEnd(Sci::Line line){owner->Hit(6,line);Sci::Position start=0;if(line>0){Sci::Line at=0;for(size_t i=0;i<text.size();++i)if(text[i]=='\n'&&++at==line){start=i+1;break;}}auto end=text.find('\n',start);return end==std::string::npos?text.size():end;}
bool Document::DeleteChars(Sci::Position p,Sci::Position n){owner->Hit(7,p,n);if(readonly)return false;p=std::clamp<Sci::Position>(p,0,text.size());n=std::clamp<Sci::Position>(n,0,text.size()-p);text.erase(p,n);owner->Shift(p+n,-n);return true;}
Sci::Position Document::InsertString(Sci::Position p,std::string_view value){owner->Hit(27,p,value.size());if(readonly)return 0;p=std::clamp<Sci::Position>(p,0,text.size());text.insert(p,value);owner->Shift(p,value.size());return value.size();}
bool Document::IsReadOnly(){owner->Hit(70);return readonly;}
Sci::Position Document::LengthNoExcept(){owner->Hit(80);return text.size();}
bool Document::IsLineEndPosition(Sci::Position p){owner->Hit(78,p);return p>=static_cast<Sci::Position>(text.size())||text[p]=='\n';}
Sci::Position Document::Length(){owner->Hit(29);return text.size();}
Sci::Line Document::LinesTotal(){owner->Hit(32);return 1+std::count(text.begin(),text.end(),'\n');}
std::string_view Document::EOLString(){owner->Hit(30);return owner->caretPolicies%2?"\r\n":"\n";}
Sci::Position Document::MovePositionOutsideChar(Sci::Position p,int direction){owner->Hit(36,p,direction);return std::clamp<Sci::Position>(p,0,text.size());}
Sci::Position Document::NextWordStart(Sci::Position p,int direction){owner->Hit(19,p,direction<0?0:1);return std::clamp<Sci::Position>(p+direction*3,0,text.size());}
Sci::Position Document::NextWordEnd(Sci::Position p,int){owner->Hit(19,p,2);return std::clamp<Sci::Position>(p+4,0,text.size());}
Sci::Position Document::LineStartPosition(Sci::Position p){owner->Hit(19,p,3);while(p>0&&text[static_cast<size_t>(p-1)]!='\n')--p;return p;}
Sci::Position Document::LineEndPosition(Sci::Position p){owner->Hit(19,p,4);while(p<static_cast<Sci::Position>(text.size())&&text[p]!='\n')++p;return p;}
LineLayout::~LineLayout(){owner->Record(66);}
int LineLayout::LineStart(int sub){owner->Hit(60,sub);return sub*step;}
AutoSurface::AutoSurface(Model*m):owner(m){owner->Hit(54);}
AutoSurface::~AutoSurface(){owner->Record(65);}
AutoSurface::operator bool()const{return owner->caretPolicies!=3;}
std::shared_ptr<LineLayout> View::RetrieveLineLayout(Sci::Line line,Model&){owner->Hit(55,line);if(owner->caretPolicies==2)return {};auto result=std::make_shared<LineLayout>();result->owner=owner;result->line=line;owner->activeLayout=result;return result;}
void View::LayoutLine(Model&,AutoSurface&,const ViewStyle&,LineLayout*layout,int width){owner->Hit(58,width);auto start=owner->pdoc->LineStart(layout->line),end=owner->pdoc->LineEnd(layout->line);layout->step=std::max(width,1);layout->lines=std::max<Sci::Position>(1,(end-start+layout->step-1)/layout->step);}
UndoGroup::UndoGroup(Document*d,bool group):document(d){d->owner->Record(0,group);}
UndoGroup::~UndoGroup(){document->owner->Record(28);}

bool Document::GetCharRange(char*output,Sci::Position start,Sci::Position length){owner->Hit(91,start,length);if(start<0||length<0||start+length>static_cast<Sci::Position>(text.size()))return false;std::copy_n(text.data()+start,static_cast<size_t>(length),output);if(owner->reenter)owner->sel.selType=Selection::SelTypes::lines;return true;}
void Document::CheckReadOnly(){owner->Hit(60);if(owner->reenter)readonly=false;}
Sci::Position Document::ClampPositionIntoDocument(Sci::Position position){owner->Hit(70,position);return std::clamp<Sci::Position>(position,0,text.size());}
struct OriginalEditor:Model{std::string RangeText(Sci::Position,Sci::Position)const;bool CopyLineRange(SelectionText*,bool=true);void CopySelectionRange(SelectionText*,bool=false);void CopyAllowLine();void CutAllowLine();void Cut();void CopyRangeToClipboard(Sci::Position,Sci::Position);void CopyText(size_t,const char*);void LineDelete();};
struct OwnedEditor:Model{std::string RangeText(Sci::Position,Sci::Position)const;bool CopyLineRange(SelectionText*,bool=true);void CopySelectionRange(SelectionText*,bool=false);void CopyAllowLine();void CutAllowLine();void Cut();void CopyRangeToClipboard(Sci::Position,Sci::Position);void CopyText(size_t,const char*);void LineDelete();};
#define Editor OriginalEditor
#include "notex_reference_editor_clipboard_range_text.inc"
#include "notex_reference_editor_clipboard_line.inc"
#include "notex_reference_editor_clipboard_selection.inc"
#include "notex_reference_editor_clipboard_copy_line.inc"
#include "notex_reference_editor_clipboard_cut_line.inc"
#include "notex_reference_editor_clipboard_cut.inc"
#include "notex_reference_editor_clipboard_copy_range.inc"
#include "notex_reference_editor_clipboard_copy_text.inc"
#include "notex_reference_editor_clipboard_delete_line.inc"
#undef Editor
#define Editor OwnedEditor
std::string Editor::RangeText(Sci::Position start,Sci::Position end)const{
#include "notex_editor_clipboard_range_text_body.inc"
}
bool Editor::CopyLineRange(SelectionText*ss,bool allowProtected){
#include "notex_editor_clipboard_line_body.inc"
}
void Editor::CopySelectionRange(SelectionText*ss,bool allowLineCopy){
#include "notex_editor_clipboard_selection_body.inc"
}
void Editor::CopyAllowLine(){
#include "notex_editor_clipboard_copy_line_body.inc"
}
void Editor::CutAllowLine(){
#include "notex_editor_clipboard_cut_line_body.inc"
}
void Editor::Cut(){
#include "notex_editor_clipboard_cut_body.inc"
}
void Editor::CopyRangeToClipboard(Sci::Position start,Sci::Position end){
#include "notex_editor_clipboard_copy_range_body.inc"
}
void Editor::CopyText(size_t length,const char*text){
#include "notex_editor_clipboard_copy_text_body.inc"
}
void Editor::LineDelete(){
#include "notex_editor_clipboard_delete_line_body.inc"
}
#undef Editor
bool Same(const SelectionText&a,const SelectionText&b){return a.AsView()==b.AsView()&&a.codePage==b.codePage&&a.characterSet==b.characterSet&&a.rectangular==b.rectangular&&a.lineCopy==b.lineCopy;}
bool Compare(){size_t cases=0;for(int seed=0;seed<160;++seed)for(int kind=0;kind<12;++kind)for(int fail=-1;fail<30;++fail){OriginalEditor a;OwnedEditor b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->document.text=seed%3==0?"abc abc\nABC abc\n\nlast":"one two one\nthree one\nfinal";if(seed%7==0)m->document.text[3]=0;m->document.readonly=seed%13==0;m->document.dbcsCodePage=seed%2?65001:949;m->vs.styles[StyleDefault].characterSet=static_cast<CharacterSet>(seed%256);m->copySeparator=seed%2?"|":"\r\n";m->throwAt=fail;m->caretPolicies=seed%4;m->sel.count=seed%17==0?64:1+seed%3;m->sel.selType=static_cast<Selection::SelTypes>(1+seed%4);m->sel.rectangular=m->sel.selType==Selection::SelTypes::rectangle||m->sel.selType==Selection::SelTypes::thin;m->reenter=seed%7==0;for(size_t r=0;r<m->sel.ranges.size();++r){const auto length=m->document.text.size();auto caret=(seed*3+r*7)%length,anchor=seed%2?caret:(seed*5+r*11)%length;if(seed%19==0)caret=anchor=0;m->sel.ranges[r]=SelectionRange(SelectionPosition(caret,seed%19==0?0:seed%3),SelectionPosition(anchor,seed%19==0?0:(seed/2)%3));}}
SelectionText sa,sb;bool va=false,vb=false,fa=false,fb=false;std::string ta,tb;auto run=[&](auto&e,SelectionText&ss,bool&value,std::string&text){const Sci::Position start=static_cast<Sci::Position>(seed%(e.document.text.size()+4))-2,end=static_cast<Sci::Position>((seed*5)%(e.document.text.size()+4))-2;switch(kind){case 0:value=e.CopyLineRange(&ss,false);break;case 1:value=e.CopyLineRange(&ss,true);break;case 2:e.CopySelectionRange(&ss,false);break;case 3:e.CopySelectionRange(&ss,true);break;case 4:text=e.RangeText(start,end);break;case 5:e.CopyAllowLine();break;case 6:e.CutAllowLine();break;case 7:e.Cut();break;case 8:e.CopyRangeToClipboard(start,end);break;case 9:e.CopyText(0,nullptr);break;case 10:{const std::string input("a\0b\r\n",5);e.CopyText(input.size(),input.data());break;}case 11:e.LineDelete();break;}};
try{run(a,sa,va,ta);}catch(...){fa=true;}try{run(b,sb,vb,tb);}catch(...){fb=true;}
if(fa!=fb||va!=vb||ta!=tb||!Same(sa,sb)||a.events!=b.events||a.sel.ranges!=b.sel.ranges||a.sel.count!=b.sel.count||a.sel.selType!=b.sel.selType||a.document.text!=b.document.text||a.document.readonly!=b.document.readonly||a.clipboard!=b.clipboard||a.copied!=b.copied){std::fprintf(stderr,"editor clipboard mismatch seed=%d kind=%d throw=%d failures=%d/%d text=%s/%s events=%zu/%zu\n",seed,kind,fail,fa,fb,a.document.text.c_str(),b.document.text.c_str(),a.events.size(),b.events.size());for(const auto&[op,x,y]:a.events)std::fprintf(stderr," A %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(const auto&[op,x,y]:b.events)std::fprintf(stderr," B %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;
}std::printf("PASS editor clipboard: %zu range/copy/cut/line-delete/rectangle-sort/metadata/NUL/readonly/watcher/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_clipboard_reference(){return NotexEditorClipboardReference::Compare();}
