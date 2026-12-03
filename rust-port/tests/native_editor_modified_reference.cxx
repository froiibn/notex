#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Position.h"
#include "CharacterType.h"
#include "Debugging.h"
#include "SplitVector.h"
#include "CellBuffer.h"
#include "notex_editor_modified_ffi.h"
namespace Scintilla::Internal{
#include "notex_reference_doc_modification_class.inc"
}
namespace NotexEditorModifiedReference{
using namespace Scintilla;using namespace Scintilla::Internal;
struct Range{Sci::Position start,end;Range(Sci::Position a,Sci::Position b):start(a),end(b){}};
#include "notex_reference_editor_modification_helpers.inc"
enum class UndoRedo{undo,redo};enum class WorkItems{none=0,style=1,updateUI=2};
struct LineLayout{enum class ValidLevel{invalid,checkTextAndStyle};};
struct Model;
struct Cache{Model*owner;void Invalidate(LineLayout::ValidLevel);};
struct View{Model*owner;Cache llc{owner};void LinesAddedOrRemoved(Sci::Line,Sci::Line);};
struct WrapPending{Sci::Line start=0,end=0;bool NeedsWrap()const{return start<end;}};
struct Document{Model*owner;int total=20,styleClock=0;bool tentative=false;Sci::Position LineStart(Sci::Line);Sci::Position LineEnd(Sci::Line);void IncrementStyleClock();int UndoCurrent();Sci::Line SciLineFromPosition(Sci::Position);bool ContainsLineEnd(const char*,Sci::Position);Sci::Line GetLastChild(Sci::Line,std::optional<FoldLevel> = {},Sci::Line=-1);Sci::Position Length();bool TentativeActive();};
struct Contraction{Model*owner;int hidden=0;std::vector<int>height;Sci::Line DocFromDisplay(Sci::Line);Sci::Line HiddenLines();void InsertLines(Sci::Line,Sci::Line);void DeleteLines(Sci::Line,Sci::Line);int GetHeight(Sci::Line);bool SetHeight(Sci::Line,int);};
struct Selection{Model*owner;std::array<Sci::Position,4>positions{};void MovePositions(bool,Sci::Position,Sci::Position);};
struct Delimiter{Model*owner;bool enabled=false;bool IsEnabled();};
struct MarginView{Delimiter highlightDelimiter;};
auto Key(const NotificationData&n){return std::make_tuple(n.nmhdr.hwndFrom,n.nmhdr.idFrom,static_cast<int>(n.nmhdr.code),n.position,n.ch,static_cast<int>(n.modifiers),static_cast<int>(n.modificationType),n.text!=nullptr,n.text&&n.length>0?std::string(n.text,n.length):std::string(),n.length,n.linesAdded,static_cast<int>(n.message),n.wParam,n.lParam,n.line,static_cast<int>(n.foldLevelNow),static_cast<int>(n.foldLevelPrev),n.margin,n.listType,n.x,n.y,n.token,n.annotationLinesAdded,static_cast<int>(n.updated),static_cast<int>(n.listCompletionMethod),static_cast<int>(n.characterSource));}
struct Model{enum class PaintState{notPainting,painting,abandoned};int seed=0,throwAt=-1;Document document{this},*pdoc=&document;Contraction contraction{this},*pcs=&contraction;View view{this};Selection sel{this};WrapPending wrapPending;struct{AnnotationVisible annotationVisible=AnnotationVisible::Hidden;EOLAnnotationVisible eolAnnotationVisible=EOLAnnotationVisible::Hidden;}vs;MarginView marginView{{this,false}};std::array<Sci::Position,2>braces{};Update needUpdateUI=Update::None;Sci::Position updateTextStart=-1;PaintState paintState=PaintState::notPainting;UndoSelectionHistoryOption undoSelectionHistoryOption=UndoSelectionHistoryOption::Disabled;ChangeHistoryOption changeHistoryOption=ChangeHistoryOption::Disabled;IdleStyling idleStyling=IdleStyling::None;AutomaticFold foldAutomatic=AutomaticFold::None;ModificationFlags modEventMask=ModificationFlags::EventMaskAll;bool commandEvents=false,willRedrawAll=false,wrapping=false,didReenter=false,inNotify=false;Sci::Line topLine=0;Sci::Position posTopLine=0;int redraws=0,scrollbars=0,wrapCalls=0;std::array<char,64>input{};std::function<void()>onNotify;std::vector<std::tuple<int,Sci::Position,Sci::Position,Sci::Position>>events;std::vector<decltype(Key(NotificationData{}))>packets;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position c=0){events.emplace_back(op,a,b,c);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected modification callback failure");}
void ContainerNeedsUpdate(Update flags){needUpdateUI=needUpdateUI|flags;if(seed%7==0&&flags==Update::Text)updateTextStart=13;}
void CheckForChangeOutsidePaint(Range r){Hit(4,r.start,r.end);if(seed%11==0)paintState=PaintState::abandoned;}
void Redraw(){Hit(6);++redraws;if(seed%5==0)paintState=paintState==PaintState::painting?PaintState::abandoned:PaintState::notPainting;}
void RememberSelectionForUndo(int index){Hit(12,index);}
void RememberSelectionOntoStack(int index){Hit(13,index);}
void NeedShown(Sci::Position position,Sci::Position length){Hit(22,position,length);if(seed%2==0)pcs->hidden=0;}
void SetScrollBars(){Hit(29);++scrollbars;if(seed%9==0){topLine=3+scrollbars;posTopLine=topLine*10;}}
bool Wrapping(){Hit(31);return wrapping;}
void NeedWrapping(Sci::Line start,Sci::Line end){Hit(35,start,end);++wrapCalls;wrapPending.start=std::min(wrapPending.start,start);wrapPending.end=std::max(wrapPending.end,end);}
void RefreshStyleData(){Hit(36);if(seed%3==0)posTopLine+=4;}
void SetAnnotationHeights(Sci::Line start,Sci::Line end){Hit(37,start,end);}
Sci::Line MaxScrollPos(){Hit(40);if(seed%7==0)topLine+=2;return 30;}
void SetTopLine(Sci::Line line){Hit(41,line);topLine=line;posTopLine=line*10;}
void SetVerticalScrollPos(){Hit(42);}
bool SynchronousStylingToVisible()const noexcept{return idleStyling==IdleStyling::None||idleStyling==IdleStyling::AfterVisible;}
void QueueIdleWork(WorkItems items,Sci::Position position){Hit(44,position,static_cast<int>(items));if(seed%13==0)paintState=PaintState::painting;}
void InvalidateRange(Sci::Position start,Sci::Position end){Hit(46,start,end);}
void RedrawSelMargin(Sci::Line line=-1,bool allAfter=false){Hit(48,line,allAfter);}
bool PaintContainsMargin(){Hit(50);if(seed%17==0)willRedrawAll=true;return seed%2==0;}
void FoldChanged(Sci::Line line,FoldLevel now,FoldLevel previous){Hit(53,line,static_cast<int>(now),static_cast<int>(previous));if(seed%5==0)commandEvents=!commandEvents;}
void RestoreSelection(Sci::Position position,UndoRedo history){Hit(55,position,static_cast<int>(history));needUpdateUI=needUpdateUI|Update::Selection;}
void NotifyChange(){Hit(58);if(seed%3==0)modEventMask=ModificationFlags::None;}
void NotifyParent(NotificationData notification){Hit(59,static_cast<int>(notification.nmhdr.code));if(notification.text!=input.data())throw std::runtime_error("notification text pointer changed");packets.push_back(Key(notification));if(onNotify&&!didReenter&&!inNotify){didReenter=true;struct Guard{bool&value;Guard(bool&v):value(v){value=true;}~Guard(){value=false;}}guard(inNotify);onNotify();}}
};
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(5,line);return std::clamp<Sci::Line>(line,0,total)*10;}
Sci::Position Document::LineEnd(Sci::Line line){owner->Hit(21,line);return std::clamp<Sci::Line>(line,0,total-1)*10+9;}
void Document::IncrementStyleClock(){owner->Hit(7);++styleClock;if(owner->seed%3==0)owner->paintState=Model::PaintState::notPainting;}
int Document::UndoCurrent(){owner->Hit(11);return owner->seed%17;}
Sci::Line Document::SciLineFromPosition(Sci::Position position){owner->Hit(18,position);return std::clamp<Sci::Line>(position/10,0,total-1);}
bool Document::ContainsLineEnd(const char*text,Sci::Position length){owner->Hit(19,length);for(Sci::Position i=0;i<length;++i)if(text[i]=='\r'||text[i]=='\n')return true;return false;}
Sci::Line Document::GetLastChild(Sci::Line line,std::optional<FoldLevel>,Sci::Line){owner->Hit(20,line);return std::min<Sci::Line>(total-1,line+owner->seed%3);}
Sci::Position Document::Length(){owner->Hit(45);return total*10;}
bool Document::TentativeActive(){owner->Hit(54);return tentative;}
Sci::Line Contraction::DocFromDisplay(Sci::Line top){owner->Hit(8,top);if(owner->seed%17==0)++owner->topLine;return std::clamp<Sci::Line>(top+1,0,owner->pdoc->total-1);}
Sci::Line Contraction::HiddenLines(){owner->Hit(17);return hidden;}
void Contraction::InsertLines(Sci::Line line,Sci::Line count){owner->Hit(23,line,count);const auto start=std::clamp<Sci::Line>(line,0,height.size());height.insert(height.begin()+start,static_cast<size_t>(count),1);owner->pdoc->total+=count;}
void Contraction::DeleteLines(Sci::Line line,Sci::Line count){owner->Hit(24,line,count);const auto start=std::clamp<Sci::Line>(line,0,height.size());const auto size=std::min<Sci::Line>(count,height.size()-start);height.erase(height.begin()+start,height.begin()+start+size);owner->pdoc->total=std::max(1,owner->pdoc->total-static_cast<int>(size));}
int Contraction::GetHeight(Sci::Line line){owner->Hit(27,line);return line>=0&&line<static_cast<Sci::Line>(height.size())?height[line]:1;}
bool Contraction::SetHeight(Sci::Line line,int value){owner->Hit(28,line,value);if(line<0||line>=static_cast<Sci::Line>(height.size()))return false;const bool changed=height[line]!=value;height[line]=value;return changed;}
void View::LinesAddedOrRemoved(Sci::Line line,Sci::Line count){owner->Hit(25,line,count);}
void Cache::Invalidate(LineLayout::ValidLevel level){owner->Hit(9,static_cast<int>(level));}
void Selection::MovePositions(bool insert,Sci::Position start,Sci::Position length){owner->Hit(14,insert,start,length);for(auto&position:positions)position=insert?MovePositionForInsertion(position,start,length):MovePositionForDeletion(position,start,length);}
bool Delimiter::IsEnabled(){owner->Hit(51);return enabled;}
struct OriginalEditor:Model{void CheckModificationForWrap(DocModification);void NotifyModified(Document*,DocModification,void*);};
struct OwnedEditor:Model{void CheckModificationForWrap(DocModification);void NotifyModified(Document*,DocModification,void*);};
#define Editor OriginalEditor
#include "notex_reference_editor_modified_wrap.inc"
#include "notex_reference_editor_modified_modified.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::CheckModificationForWrap(DocModification mh){
#include "notex_editor_modified_wrap_body.inc"
}
void Editor::NotifyModified(Document*,DocModification mh,void*){
#include "notex_editor_modified_modified_body.inc"
}
#undef Editor
void Initialize(Model&m,int seed,int fail){m.seed=seed;m.throwAt=fail;m.needUpdateUI=static_cast<Update>(seed%8);m.updateTextStart=seed%3==0?-1:seed%20;m.paintState=static_cast<Model::PaintState>(seed%3);m.undoSelectionHistoryOption=static_cast<UndoSelectionHistoryOption>(seed%4);m.changeHistoryOption=static_cast<ChangeHistoryOption>(seed%8);m.idleStyling=static_cast<IdleStyling>(seed%4);m.foldAutomatic=static_cast<AutomaticFold>(seed%8);m.modEventMask=static_cast<ModificationFlags>(seed%7==0?0:seed%11==0?4:0x7fffff);m.commandEvents=seed%2==0;m.willRedrawAll=seed%5==0;m.wrapping=seed%3!=0;m.wrapPending={seed%8,seed%16};m.topLine=seed%15;m.posTopLine=m.topLine*10;m.braces={seed%50,(seed*3)%50};m.sel.positions={0,12,25,70};m.contraction.hidden=seed%4;m.contraction.height.resize(20,1);m.document.tentative=seed%6==0;m.vs.annotationVisible=static_cast<AnnotationVisible>(seed%4);m.vs.eolAnnotationVisible=static_cast<EOLAnnotationVisible>(seed%3);m.marginView.highlightDelimiter.enabled=seed%3==0;for(size_t i=0;i<m.input.size();++i)m.input[i]=i%7==0?'\n':i%11==0?'\r':static_cast<char>('a'+i%26);}
bool Same(const Model&a,const Model&b){return a.events==b.events&&a.packets==b.packets&&a.document.total==b.document.total&&a.document.styleClock==b.document.styleClock&&a.contraction.height==b.contraction.height&&a.contraction.hidden==b.contraction.hidden&&a.sel.positions==b.sel.positions&&a.braces==b.braces&&a.needUpdateUI==b.needUpdateUI&&a.updateTextStart==b.updateTextStart&&a.paintState==b.paintState&&a.wrapPending.start==b.wrapPending.start&&a.wrapPending.end==b.wrapPending.end&&a.topLine==b.topLine&&a.posTopLine==b.posTopLine&&a.redraws==b.redraws&&a.scrollbars==b.scrollbars&&a.wrapCalls==b.wrapCalls&&a.modEventMask==b.modEventMask&&a.commandEvents==b.commandEvents&&a.willRedrawAll==b.willRedrawAll&&a.didReenter==b.didReenter&&a.inNotify==b.inNotify;}
bool Compare(){size_t cases=0;uint32_t random=0x71931377;const auto next=[&](){random=random*1664525+1013904223;return random;};for(int seed=0;seed<200;++seed)for(int kind=0;kind<2;++kind)for(int mode=0;mode<40;++mode)for(int fail:{-1,1,2,3,4,5,6,7,8,9,10,11,12,15,20,30,40}){OriginalEditor a;OwnedEditor b;Initialize(a,seed,fail);Initialize(b,seed,fail);const uint32_t flags=mode<23?1u<<mode:next()&0x7fffff;const Sci::Position position=seed%180,length=seed%13,lines=mode%3==0?seed%5-2:0;DocModification ma(static_cast<ModificationFlags>(flags),position,length,lines,a.input.data(),seed%20,seed%180),mb=ma;mb.text=b.input.data();ma.foldLevelNow=mb.foldLevelNow=static_cast<FoldLevel>(0x400+seed%5+(seed%2?0x2000:0));ma.foldLevelPrev=mb.foldLevelPrev=static_cast<FoldLevel>(0x400+seed%7+(seed%3?0x2000:0));ma.annotationLinesAdded=mb.annotationLinesAdded=(Sci::Line{1}<<33)+seed%4-2;ma.token=mb.token=(Sci::Position{1}<<40)+seed%17;if(seed%17==0){a.onNotify=[&](){DocModification nested(ModificationFlags::ChangeStyle,5,2,0,a.input.data(),1);a.NotifyModified(nullptr,nested,nullptr);};b.onNotify=[&](){DocModification nested(ModificationFlags::ChangeStyle,5,2,0,b.input.data(),1);b.NotifyModified(nullptr,nested,nullptr);};}bool fa=false,fb=false;try{if(kind)a.CheckModificationForWrap(ma);else a.NotifyModified(nullptr,ma,nullptr);}catch(...){fa=true;}try{if(kind)b.CheckModificationForWrap(mb);else b.NotifyModified(nullptr,mb,nullptr);}catch(...){fb=true;}if(fa!=fb||!Same(a,b)){std::fprintf(stderr,"editor modification mismatch seed=%d kind=%d mode=%d flags=%x throw=%d failures=%d/%d events=%zu/%zu packets=%zu/%zu\n",seed,kind,mode,flags,fail,fa,fb,a.events.size(),b.events.size(),a.packets.size(),b.packets.size());for(const auto&[op,x,y,z]:a.events)std::fprintf(stderr," A %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));for(const auto&[op,x,y,z]:b.events)std::fprintf(stderr," B %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));return false;}++cases;}
std::printf("PASS editor modifications: %zu every-flag/combined-flags/selection-braces/wrap-height/style-scroll/undo/packet/notify-reentry/partial-throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_modified_reference(){return NotexEditorModifiedReference::Compare();}
