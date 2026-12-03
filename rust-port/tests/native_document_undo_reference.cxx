#include <algorithm>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
enum class ActionType:unsigned char {insert,remove,container};
struct Action {ActionType at=ActionType::insert;bool mayCoalesce=false;Sci::Position position=0;const char *data="abc";Sci::Position lenData=0;};
enum class ModificationFlags {InsertText=1,DeleteText=2,Undo=0x20,Redo=0x40,MultiStepUndoRedo=0x80,LastStepInUndoRedo=0x100,BeforeInsert=0x400,BeforeDelete=0x800,MultilineUndoRedo=0x1000,Container=0x40000};
constexpr ModificationFlags operator|(ModificationFlags a,ModificationFlags b){return static_cast<ModificationFlags>(static_cast<int>(a)|static_cast<int>(b));}
ModificationFlags &operator|=(ModificationFlags &a,ModificationFlags b){return a=a|b;}
struct DocModification {
	ModificationFlags modificationType;Sci::Position position,length;Sci::Line linesAdded;const char *text;Sci::Position token=0,newPos=-1;
	explicit DocModification(ModificationFlags f,Sci::Position p=0,Sci::Position n=0,Sci::Line added=0,const char *s=nullptr,Sci::Line=0,Sci::Position next=-1):modificationType(f),position(p),length(n),linesAdded(added),text(s),newPos(next){}
	DocModification(ModificationFlags f,const Action &a):DocModification(f,a.position,a.lenData,0,a.data){}
};
struct Range {Sci::Position start=0,end=0;Range()=default;Range(Sci::Position a,Sci::Position b):start(a),end(b){}bool Contains(Sci::Position p)const noexcept{return start<end?(p>=start&&p<=end):(p<=start&&p>=end);}};
struct Buffer {
	bool readonly=false,collect=true,saved=false,tentative=true;Sci::Position length=8,lines=2;size_t index=0;std::vector<Action> actions;std::function<void(int,Sci::Position)> event;
	bool IsReadOnly()const noexcept{return readonly;}bool IsCollectingUndo()const noexcept{return collect;}bool IsSavePoint()const noexcept{return saved;}
	int StartUndo(){event(1,0);index=0;return static_cast<int>(actions.size());}int StartRedo(){event(2,0);index=0;return static_cast<int>(actions.size());}int TentativeSteps(){event(3,0);index=0;return static_cast<int>(actions.size());}
	Action GetUndoStep(){event(4,index);return actions[index];}Action GetRedoStep(){event(5,index);return actions[index];}
	void Perform(bool redo){event(redo?6:7,index);const auto action=actions[index];if(action.at!=ActionType::container){const bool insert=action.at==(redo?ActionType::insert:ActionType::remove);length+=insert?action.lenData:-action.lenData;lines+=insert?1:-1;}++index;saved=!saved;}
	void PerformUndoStep(){Perform(false);}void PerformRedoStep(){Perform(true);}void TentativeCommit(){event(8,0);tentative=false;}
};
using Event=std::tuple<int,int,Sci::Position,Sci::Position,Sci::Position,Sci::Position,Sci::Position,int>;
struct Base {
	Buffer cb;int enteredModification=0;Sci::Position endStyled=90;std::function<void(int,Sci::Position)> event;std::function<void(DocModification)> notify;
	bool TentativeActive()const noexcept{return cb.tentative;}void CheckReadOnly(){event(0,0);}Sci::Line LinesTotal()const noexcept{return cb.lines;}Sci::Position LengthNoExcept()const noexcept{return cb.length;}
	Sci::Position NextPosition(Sci::Position p,int step){event(9,p);return p+step;}void ModifiedAt(Sci::Position p){event(10,p);endStyled=std::min(endStyled,p);}void NotifySavePoint(bool saved){event(11,saved);}void NotifyModified(DocModification m){notify(m);}
};
#define DECLARE_DOCUMENT struct Document:Base {Sci::Position Undo();Sci::Position Redo();void TentativeUndo();};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_undo.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_undo_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;Sci::Position result,end,length,lines;int entered;size_t index;bool saved,tentative;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&result==b.result&&end==b.end&&length==b.length&&lines==b.lines&&entered==b.entered&&index==b.index&&saved==b.saved&&tentative==b.tentative;}};
template<class D>Result Run(int mode,int flags,int sequence,int count,int action,int failure) {
	D d;Result r{};int events=0;bool recurse=false;d.cb.readonly=flags&1;d.cb.collect=flags&2;d.cb.saved=flags&4;d.cb.tentative=flags&8;d.enteredModification=flags&16;
	for(int i=0;i<count;++i){Action a;a.at=static_cast<ActionType>(sequence%3);sequence/=3;a.position=flags&32?(i%2?0:2):8-i;a.lenData=1+i%3;d.cb.actions.push_back(a);}
	d.event=[&](int op,Sci::Position p){r.events.emplace_back(op,0,p,0,0,d.endStyled,d.cb.length,d.enteredModification);if(events++==failure)throw std::runtime_error("failure");if(op==0&&action==1)d.cb.readonly=false;};d.cb.event=d.event;
	d.notify=[&](DocModification m){r.events.emplace_back(12,static_cast<int>(m.modificationType),m.position,m.length,m.linesAdded,m.token,m.newPos,d.enteredModification);if(events++==failure)throw std::runtime_error("failure");if(action==2)d.cb.readonly=true;if(action==3)d.cb.collect=false;if(action==4&&!recurse){recurse=true;const auto pos=d.Undo();r.events.emplace_back(13,0,pos,0,0,0,0,d.enteredModification);recurse=false;}};
	try{if(mode==2){d.TentativeUndo();r.result=-1;}else r.result=mode==1?d.Redo():d.Undo();}catch(const std::exception &e){r.error=e.what();}
	r.end=d.endStyled;r.length=d.cb.length;r.lines=d.cb.lines;r.entered=d.enteredModification;r.index=d.cb.index;r.saved=d.cb.saved;r.tentative=d.cb.tentative;return r;
}
}
extern "C" bool notex_compare_document_undo_reference(){
	size_t cases=0;
	for(int mode=0;mode<3;++mode)for(int flags=0;flags<64;++flags)for(int count=0;count<=4;++count){int combinations=1;for(int i=0;i<count;++i)combinations*=3;for(int sequence=0;sequence<combinations;++sequence)for(int action=0;action<5;++action)for(int failure=-1;failure<17;++failure){
		if(!(Run<Original::Document>(mode,flags,sequence,count,action,failure)==Run<Port::Document>(mode,flags,sequence,count,action,failure))){std::fprintf(stderr,"undo mismatch %d %d %d %d %d %d\n",mode,flags,sequence,count,action,failure);return false;}++cases;
	}}
	std::printf("document undo original differential passed: %zu cases\n",cases);return true;
}
