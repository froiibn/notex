#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Position.h"
#include "notex_editor_notifications_ffi.h"
namespace NotexEditorNotificationsReference{
using namespace Scintilla;
struct Point{double x=0,y=0;Point(double a=0,double b=0):x(a),y(b){}};
auto Key(const NotificationData&n){return std::make_tuple(n.nmhdr.hwndFrom,n.nmhdr.idFrom,static_cast<int>(n.nmhdr.code),n.position,n.ch,static_cast<int>(n.modifiers),static_cast<int>(n.modificationType),n.text,n.length,n.linesAdded,static_cast<int>(n.message),n.wParam,n.lParam,n.line,static_cast<int>(n.foldLevelNow),static_cast<int>(n.foldLevelPrev),n.margin,n.listType,n.x,n.y,n.token,n.annotationLinesAdded,static_cast<int>(n.updated),static_cast<int>(n.listCompletionMethod),static_cast<int>(n.characterSource));}
struct Model;struct Decorations{Model*owner;int mask=0;bool clicked=false;int AllOnFor(Sci::Position);bool ClickNotified();void SetClickNotified(bool);};
struct Document{Model*owner;Decorations decoration{owner},*decorations=&decoration;Sci::Position LineStart(Sci::Line);Sci::Line SciLineFromPosition(Sci::Position);FoldLevel GetFoldLevel(Sci::Line);};
struct Margin{bool sensitive=false;int mask=0;};struct ViewStyle{Model*owner;std::array<Margin,4>ms;double external=0.0;int margin=0;double ExternalMarginWidth();int MarginFromLocation(Point);};
struct Model{int seed=0,throwAt=-1;Document document{this},*pdoc=&document;ViewStyle vs{this};ChangeHistoryOption changeHistoryOption=ChangeHistoryOption::Disabled;AutomaticFold foldAutomatic=AutomaticFold::None;Update needUpdateUI=Update::None;Sci::Position updateTextStart=-1;bool needRedoRemembered=true;std::vector<std::tuple<int,Sci::Position,Sci::Position,Sci::Position>>events;std::vector<decltype(Key(NotificationData{}))>packets;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,Sci::Position c=0){events.emplace_back(op,a,b,c);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected notification callback failure");}
void NotifyParent(NotificationData packet){Hit(100,static_cast<int>(packet.nmhdr.code));packets.push_back(Key(packet));if(seed%5==0){needUpdateUI=Update::Content;updateTextStart=17;}}
void Redraw(){Hit(1);if(seed%7==0)changeHistoryOption=ChangeHistoryOption::Disabled;}
Sci::Line LineFromLocation(Point p){Hit(2,static_cast<Sci::Position>(p.x*100),static_cast<Sci::Position>(p.y*100));return static_cast<Sci::Line>(p.y/4);}
Sci::Position PositionFromLocation(Point p,bool invalid){Hit(3,static_cast<Sci::Position>(p.x*100),static_cast<Sci::Position>(p.y*100),invalid);if(seed%3==0)vs.external+=2.5;return static_cast<Sci::Position>(p.x)+static_cast<Sci::Position>(p.y)*10;}
void RememberCurrentSelectionForRedoOntoStack(){Hit(9);needRedoRemembered=false;}
void FoldAll(FoldAction action){Hit(20,static_cast<int>(action));foldAutomatic=AutomaticFold::None;}
void FoldExpand(Sci::Line line,FoldAction action,FoldLevel level){Hit(21,line,static_cast<int>(action),static_cast<int>(level));}
void FoldLine(Sci::Line line,FoldAction action){Hit(22,line,static_cast<int>(action));}
};
int Decorations::AllOnFor(Sci::Position p){owner->Hit(10,p);if(owner->seed%11==0)clicked=!clicked;return mask;}
bool Decorations::ClickNotified(){owner->Hit(11);return clicked;}
void Decorations::SetClickNotified(bool click){owner->Hit(12,click);clicked=click;}
Sci::Position Document::LineStart(Sci::Line line){owner->Hit(15,line);return line*10;}
Sci::Line Document::SciLineFromPosition(Sci::Position pos){owner->Hit(18,pos);return pos/10;}
FoldLevel Document::GetFoldLevel(Sci::Line line){owner->Hit(23,line);return static_cast<FoldLevel>(0x400+(owner->seed%3==0?0x2000:0));}
double ViewStyle::ExternalMarginWidth(){owner->Hit(7);return external;}
int ViewStyle::MarginFromLocation(Point p){owner->Hit(13,static_cast<Sci::Position>(p.x*100),static_cast<Sci::Position>(p.y*100));return margin;}
struct OriginalEditor:Model{void NotifyFocus(bool);void NotifyStyleToNeeded(Sci::Position);void NotifyGroupCompleted(Document*,void*)noexcept;void NotifyChar(int,CharacterSource);void NotifySavePoint(bool);void NotifyModifyAttempt();void NotifyDoubleClick(Point,KeyMod);void NotifyHotSpotDoubleClicked(Sci::Position,KeyMod);void NotifyHotSpotClicked(Sci::Position,KeyMod);void NotifyHotSpotReleaseClick(Sci::Position,KeyMod);bool NotifyUpdateUI();void NotifyPainted();void NotifyIndicatorClick(bool,Sci::Position,KeyMod);bool NotifyMarginClick(Point,KeyMod);bool NotifyMarginRightClick(Point,KeyMod);void NotifyNeedShown(Sci::Position,Sci::Position);void NotifyDwelling(Point,bool);void NotifyZoom();void NotifyMacroRecord(Message,uptr_t,sptr_t);void ContainerNeedsUpdate(Update)noexcept;};
struct OwnedEditor:Model{void NotifyFocus(bool);void NotifyStyleToNeeded(Sci::Position);void NotifyGroupCompleted(Document*,void*)noexcept;void NotifyChar(int,CharacterSource);void NotifySavePoint(bool);void NotifyModifyAttempt();void NotifyDoubleClick(Point,KeyMod);void NotifyHotSpotDoubleClicked(Sci::Position,KeyMod);void NotifyHotSpotClicked(Sci::Position,KeyMod);void NotifyHotSpotReleaseClick(Sci::Position,KeyMod);bool NotifyUpdateUI();void NotifyPainted();void NotifyIndicatorClick(bool,Sci::Position,KeyMod);bool NotifyMarginClick(Point,KeyMod);bool NotifyMarginRightClick(Point,KeyMod);void NotifyNeedShown(Sci::Position,Sci::Position);void NotifyDwelling(Point,bool);void NotifyZoom();void NotifyMacroRecord(Message,uptr_t,sptr_t);void ContainerNeedsUpdate(Update)noexcept;};
#define Editor OriginalEditor
#include "notex_reference_editor_notifications_focus.inc"
#include "notex_reference_editor_notifications_style.inc"
#include "notex_reference_editor_notifications_group.inc"
#include "notex_reference_editor_notifications_char.inc"
#include "notex_reference_editor_notifications_save.inc"
#include "notex_reference_editor_notifications_modify_attempt.inc"
#include "notex_reference_editor_notifications_double.inc"
#include "notex_reference_editor_notifications_hot_double.inc"
#include "notex_reference_editor_notifications_hot_click.inc"
#include "notex_reference_editor_notifications_hot_release.inc"
#include "notex_reference_editor_notifications_update.inc"
#include "notex_reference_editor_notifications_painted.inc"
#include "notex_reference_editor_notifications_indicator.inc"
#include "notex_reference_editor_notifications_margin.inc"
#include "notex_reference_editor_notifications_right_margin.inc"
#include "notex_reference_editor_notifications_need_shown.inc"
#include "notex_reference_editor_notifications_dwelling.inc"
#include "notex_reference_editor_notifications_zoom.inc"
#include "notex_reference_editor_notifications_macro.inc"
#include "notex_reference_editor_notifications_container.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::NotifyFocus(bool focus){
#include "notex_editor_notifications_focus_body.inc"
}
void Editor::NotifyStyleToNeeded(Sci::Position endStyleNeeded){
#include "notex_editor_notifications_style_body.inc"
}
void Editor::NotifyGroupCompleted(Document*,void*)noexcept{
#include "notex_editor_notifications_group_body.inc"
}
void Editor::NotifyChar(int ch,CharacterSource charSource){
#include "notex_editor_notifications_char_body.inc"
}
void Editor::NotifySavePoint(bool isSavePoint){
#include "notex_editor_notifications_save_body.inc"
}
void Editor::NotifyModifyAttempt(){
#include "notex_editor_notifications_modify_attempt_body.inc"
}
void Editor::NotifyDoubleClick(Point pt,KeyMod modifiers){
#include "notex_editor_notifications_double_body.inc"
}
void Editor::NotifyHotSpotDoubleClicked(Sci::Position position,KeyMod modifiers){
#include "notex_editor_notifications_hot_double_body.inc"
}
void Editor::NotifyHotSpotClicked(Sci::Position position,KeyMod modifiers){
#include "notex_editor_notifications_hot_click_body.inc"
}
void Editor::NotifyHotSpotReleaseClick(Sci::Position position,KeyMod modifiers){
#include "notex_editor_notifications_hot_release_body.inc"
}
bool Editor::NotifyUpdateUI(){
#include "notex_editor_notifications_update_body.inc"
}
void Editor::NotifyPainted(){
#include "notex_editor_notifications_painted_body.inc"
}
void Editor::NotifyIndicatorClick(bool click,Sci::Position position,KeyMod modifiers){
#include "notex_editor_notifications_indicator_body.inc"
}
bool Editor::NotifyMarginClick(Point pt,KeyMod modifiers){
#include "notex_editor_notifications_margin_body.inc"
}
bool Editor::NotifyMarginRightClick(Point pt,KeyMod modifiers){
#include "notex_editor_notifications_right_margin_body.inc"
}
void Editor::NotifyNeedShown(Sci::Position pos,Sci::Position len){
#include "notex_editor_notifications_need_shown_body.inc"
}
void Editor::NotifyDwelling(Point pt,bool state){
#include "notex_editor_notifications_dwelling_body.inc"
}
void Editor::NotifyZoom(){
#include "notex_editor_notifications_zoom_body.inc"
}
void Editor::NotifyMacroRecord(Message iMessage,uptr_t wParam,sptr_t lParam){
#include "notex_editor_notifications_macro_body.inc"
}
void Editor::ContainerNeedsUpdate(Update flags)noexcept{
#include "notex_editor_notifications_container_body.inc"
}
#undef Editor
void Initialize(Model&m,int seed,int fail){m.seed=seed;m.throwAt=fail;m.changeHistoryOption=static_cast<ChangeHistoryOption>(seed%4);m.needUpdateUI=static_cast<Update>(seed%32);m.updateTextStart=seed%20-1;m.foldAutomatic=static_cast<AutomaticFold>(seed%8);m.vs.external=(seed%13)*.5;m.vs.margin=seed%5-1;for(size_t i=0;i<m.vs.ms.size();++i){m.vs.ms[i].sensitive=(seed+i)%3!=0;m.vs.ms[i].mask=seed%2?MaskFolders:0;}m.document.decoration.mask=seed%4;m.document.decoration.clicked=seed%3==0;}
bool Same(const Model&a,const Model&b){return a.events==b.events&&a.packets==b.packets&&a.needUpdateUI==b.needUpdateUI&&a.updateTextStart==b.updateTextStart&&a.document.decoration.clicked==b.document.decoration.clicked&&a.changeHistoryOption==b.changeHistoryOption&&a.foldAutomatic==b.foldAutomatic&&a.needRedoRemembered==b.needRedoRemembered&&a.vs.external==b.vs.external;}
bool Compare(){size_t cases=0;for(int seed=0;seed<240;++seed)for(int kind=0;kind<19;++kind)for(int fail=-1;fail<10;++fail){OriginalEditor a;OwnedEditor b;Initialize(a,seed,fail);Initialize(b,seed,fail);const Point point(seed%31-3.75,seed%41-4.25);const auto mods=static_cast<KeyMod>(seed%16);const Sci::Position position=seed%40-2;auto run=[&](auto&e){switch(kind){case 0:e.NotifyFocus(seed%2);break;case 1:e.NotifyStyleToNeeded(position);break;case 2:e.NotifyGroupCompleted(nullptr,nullptr);break;case 3:e.NotifyChar(seed*0x1234,static_cast<CharacterSource>(seed%5));break;case 4:e.NotifySavePoint(seed%2);break;case 5:e.NotifyModifyAttempt();break;case 6:e.NotifyDoubleClick(point,mods);break;case 7:e.NotifyHotSpotDoubleClicked(position,mods);break;case 8:e.NotifyHotSpotClicked(position,mods);break;case 9:e.NotifyHotSpotReleaseClick(position,mods);break;case 10:return e.NotifyUpdateUI();case 11:e.NotifyPainted();break;case 12:e.NotifyIndicatorClick(seed%2,position,mods);break;case 13:return e.NotifyMarginClick(point,mods);case 14:return e.NotifyMarginRightClick(point,mods);case 15:e.NotifyNeedShown(position,seed%20-3);break;case 16:e.NotifyDwelling(point,seed%2);break;case 17:e.NotifyZoom();break;case 18:e.NotifyMacroRecord(seed%3==0?Message::Cut:Message::NewLine,(uptr_t{1}<<48)+seed,-(sptr_t{1}<<44)+seed);break;}return false;};bool fa=false,fb=false,va=false,vb=false;try{va=run(a);}catch(...){fa=true;}try{vb=run(b);}catch(...){fb=true;}if(fa!=fb||va!=vb||!Same(a,b)){std::fprintf(stderr,"editor notification mismatch seed=%d kind=%d throw=%d failures=%d/%d values=%d/%d packets=%zu/%zu events=%zu/%zu\n",seed,kind,fail,fa,fb,va,vb,a.packets.size(),b.packets.size(),a.events.size(),b.events.size());for(const auto&[op,x,y,z]:a.events)std::fprintf(stderr," A %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));for(const auto&[op,x,y,z]:b.events)std::fprintf(stderr," B %d %lld %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y),static_cast<long long>(z));return false;}++cases;}
for(int message=-20;message<6200;++message){OriginalEditor a;OwnedEditor b;Initialize(a,1,-1);Initialize(b,1,-1);a.NotifyMacroRecord(static_cast<Message>(message),~uptr_t{0},-(sptr_t{1}<<46));b.NotifyMacroRecord(static_cast<Message>(message),~uptr_t{0},-(sptr_t{1}<<46));if(!Same(a,b)){std::fprintf(stderr,"macro mismatch message=%d\n",message);return false;}++cases;}
for(int flags:{-1,0,1,2,4,8,16,32,0x7fffffff})for(int current:{-1,0,1,2,4,8,16,32,0x7fffffff}){OriginalEditor a;OwnedEditor b;a.needUpdateUI=b.needUpdateUI=static_cast<Update>(current);a.ContainerNeedsUpdate(static_cast<Update>(flags));b.ContainerNeedsUpdate(static_cast<Update>(flags));if(a.needUpdateUI!=b.needUpdateUI)return false;++cases;}
std::printf("PASS editor notifications: %zu packet-fields/macro-allmessages/readonly-attempt/fold-click/dwell/UI-reentry/ignored-group/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_notifications_reference(){return NotexEditorNotificationsReference::Compare();}
