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
#include "notex_editor_replace_ffi.h"
namespace NotexEditorReplaceReference{
using XYPOSITION=double;using namespace Scintilla;using Scintilla::Internal::SelectionPosition;using Scintilla::Internal::SelectionRange;using Scintilla::Internal::SelectionSegment;
enum class ReplaceType{basic,patterns,minimal};
enum class CaseMapping{Same,Upper,Lower,Capitalize};
struct Range{Sci::Position start=0,end=0;Range()=default;Range(Sci::Position a,Sci::Position b):start(a),end(b){}bool Empty()const{return start==end;}};
bool IsEOLCharacter(char c){return c=='\r'||c=='\n';}
template<class T,class...V>bool AnyOf(T v,V...values){return((v==values)||...);}
struct Point{double x=0,y=0;Point()=default;Point(double a,double b):x(a),y(b){}};
struct Model;
struct PRectangle{double width=0;double Width()const{return width;}};
struct LineLayout{Model*owner;int lines=1;Sci::Line line=0;int step=3;~LineLayout();int LineStart(int);};
struct AutoSurface{Model*owner;explicit AutoSurface(Model*);~AutoSurface();explicit operator bool()const;};
struct Style{double spaceWidth=1.0;};struct ViewStyle{std::array<Style,5>styles;};
struct View{Model*owner;std::shared_ptr<LineLayout>RetrieveLineLayout(Sci::Line,Model&);void LayoutLine(Model&,AutoSurface&,const ViewStyle&,LineLayout*,int);};
struct Ranges{std::array<SelectionRange,4>ranges;bool rectangular=false;SelectionRange rectangularRange;bool IsRectangular()const{return rectangular;}SelectionRange Rectangular()const{return rectangularRange;}void Clear(){count=1;rectangular=false;ranges[0]=SelectionRange(0);}void SetSelection(SelectionRange r){ranges[0]=r;}size_t count=3;size_t Count()const{return count;}SelectionRange&Range(size_t i){return ranges[i];}SelectionRange&RangeMain(){return ranges[0];}Sci::Position MainCaret(){return ranges[0].caret.Position();}void DropAdditionalRanges(){count=1;}void RemoveDuplicates(){}};
struct Document{Model*owner;std::string substitute;void CheckPosition(Sci::Position);const char*SubstituteByPosition(const char*,Sci::Position*);void TrimReplacement(std::string_view&,Range&)const noexcept;std::string text;bool readonly=false;Sci::Line SciLineFromPosition(Sci::Position);Sci::Position LineStart(Sci::Line);Sci::Position LineEnd(Sci::Line);bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,std::string_view);bool IsReadOnly();Sci::Position LengthNoExcept();bool IsLineEndPosition(Sci::Position);Sci::Position InsertString(Sci::Position p,const char*t,size_t n){return InsertString(p,std::string_view(t,n));}Sci::Position Length();Sci::Line LinesTotal();std::string_view EOLString();Sci::Position MovePositionOutsideChar(Sci::Position,int);Sci::Position NextWordStart(Sci::Position,int);Sci::Position NextWordEnd(Sci::Position,int);Sci::Position LineStartPosition(Sci::Position);Sci::Position LineEndPosition(Sci::Position);};
struct UndoGroup{Document*document;UndoGroup(Document*,bool=true);~UndoGroup();};
struct Model{
Ranges sel;std::weak_ptr<LineLayout>activeLayout;View view{this};ViewStyle vs;SelectionSegment targetRange;Document document{this},*pdoc=&document;bool additionalSelectionTyping=true;int caretPolicies=0,throwAt=-1,reenter=0;std::vector<std::tuple<int,Sci::Position,Sci::Position>>events;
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
void MovePositionTo(SelectionPosition p){Hit(17,p.Position());sel.RangeMain()=SelectionRange(p);}
};
Sci::Line Document::SciLineFromPosition(Sci::Position p){owner->Hit(4,p);p=std::clamp<Sci::Position>(p,0,text.size());return std::count(text.begin(),text.begin()+p,'\n');}
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(5,line);if(line<=0)return 0;for(size_t i=0;i<text.size();++i)if(text[i]=='\n'&&--line==0)return i+1;return text.size();}
Sci::Position Document::LineEnd(Sci::Line line){owner->Hit(6,line);Sci::Position start=0;if(line>0){Sci::Line at=0;for(size_t i=0;i<text.size();++i)if(text[i]=='\n'&&++at==line){start=i+1;break;}}auto end=text.find('\n',start);return end==std::string::npos?text.size():end;}
bool Document::DeleteChars(Sci::Position p,Sci::Position n){owner->Hit(7,p,n);if(readonly)return false;p=std::clamp<Sci::Position>(p,0,text.size());n=std::clamp<Sci::Position>(n,0,text.size()-p);text.erase(p,n);owner->Shift(p+n,-n);if(owner->reenter){owner->targetRange={SelectionPosition(17,2),SelectionPosition(18,3)};substitute="DELETED-CAPTURE-CACHE";}return true;}
Sci::Position Document::InsertString(Sci::Position p,std::string_view value){owner->Hit(27,p,value.size());if(readonly)return 0;p=std::clamp<Sci::Position>(p,0,text.size());text.insert(p,value);owner->Shift(p,value.size());if(owner->reenter){owner->targetRange={SelectionPosition(11,1),SelectionPosition(14,4)};substitute="INSERTED-CAPTURE-CACHE";}return value.size();}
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

void Document::CheckPosition(Sci::Position position){owner->Hit(90,position);if(position<0||position>static_cast<Sci::Position>(text.size()))throw std::out_of_range("target position");}
const char*Document::SubstituteByPosition(const char*pattern,Sci::Position*length){owner->Hit(20,*length);if(owner->caretPolicies==1)return nullptr;substitute="<"+std::string(pattern,*length)+">";if(owner->caretPolicies==2)substitute.insert(1,1,'\0');*length=substitute.size();return substitute.c_str();}
void Document::TrimReplacement(std::string_view&replacement,Range&range)const noexcept{const auto at=[&](Sci::Position p){return p>=0&&p<static_cast<Sci::Position>(text.size())?text[p]:0;};while(!replacement.empty()&&!range.Empty()&&replacement.front()==at(range.start)){replacement.remove_prefix(1);++range.start;}while(!replacement.empty()&&!range.Empty()&&replacement.back()==at(range.end-1)){replacement.remove_suffix(1);--range.end;}}
struct OriginalEditor:Model{Sci::Position GetTag(char*,int);Sci::Position ReplaceTarget(ReplaceType,std::string_view);};
struct OwnedEditor:Model{Sci::Position GetTag(char*,int);Sci::Position ReplaceTarget(ReplaceType,std::string_view);};
#define Editor OriginalEditor
#include "notex_reference_editor_replace_tag.inc"
#include "notex_reference_editor_replace_replace.inc"
#undef Editor
#define Editor OwnedEditor
Sci::Position Editor::GetTag(char*tagValue,int tagNumber){
#include "notex_editor_replace_tag_body.inc"
}
Sci::Position Editor::ReplaceTarget(ReplaceType replaceType,std::string_view text){
#include "notex_editor_replace_replace_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<220;++seed)for(int kind=0;kind<6;++kind)for(int fail=-1;fail<32;++fail){OriginalEditor a;OwnedEditor b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->document.text="abcPREFIX middle SUFFIXxyz\nlast";m->document.readonly=seed%13==0;m->caretPolicies=seed%4;m->throwAt=fail;m->reenter=seed%7==0;const Sci::Position start=seed%7==0?4:seed%17==0?-1:seed%26,end=seed%9==0?start:(seed*5)%30;m->targetRange={SelectionPosition(start,seed%4),SelectionPosition(end,(seed/2)%4)};m->sel.ranges[0]=SelectionRange(m->targetRange.start,m->targetRange.end);}
std::array<char,128>oa,ob;oa.fill('!');ob.fill('!');Sci::Position pa=-99,pb=-99;bool fa=false,fb=false;const std::string patterns[]={"","abcPREFIX middle SUFFIXxyz","mid",std::string("a\0b\r\n",5),"PREFIX middle SUFFIX","\\1-\\2"};auto run=[&](auto&e,auto&output){if(kind>=3)return e.GetTag(kind==5?nullptr:output.data(),seed%14-2);return e.ReplaceTarget(static_cast<ReplaceType>(kind),patterns[seed%6]);};try{pa=run(a,oa);}catch(...){fa=true;}try{pb=run(b,ob);}catch(...){fb=true;}
if(fa!=fb||pa!=pb||oa!=ob||a.events!=b.events||!(a.targetRange==b.targetRange)||a.document.text!=b.document.text||a.document.substitute!=b.document.substitute||a.sel.ranges!=b.sel.ranges){std::fprintf(stderr,"editor replacement mismatch seed=%d kind=%d throw=%d failures=%d/%d result=%lld/%lld text=%s/%s events=%zu/%zu\n",seed,kind,fail,fa,fb,static_cast<long long>(pa),static_cast<long long>(pb),a.document.text.c_str(),b.document.text.c_str(),a.events.size(),b.events.size());for(const auto&[op,x,y]:a.events)std::fprintf(stderr," A %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(const auto&[op,x,y]:b.events)std::fprintf(stderr," B %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;
}std::printf("PASS editor replacement: %zu basic/minimal/captures/tag/virtual-space/readonly/reentrant-cache/undo/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_replace_reference(){return NotexEditorReplaceReference::Compare();}
