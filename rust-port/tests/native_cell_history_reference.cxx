#include <cstddef>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <utility>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
namespace {
constexpr int coalesceFlag=0x100;
enum class ActionType:unsigned char {insert,remove,container};
struct Step {int type;Sci::Position position,length;};
struct Environment {
	using Event=std::tuple<int,Sci::Position,Sci::Position,bool,bool,int>;
	std::vector<Event> events;
	int fail=-1,next=0;bool mismatch=false;
	Environment(){events.reserve(256);}
	void Record(int kind,Sci::Position a=0,Sci::Position b=0,bool c=false,bool d=false,int id=0,bool canThrow=true) {
		events.emplace_back(kind,a,b,c,d,id);
		if(canThrow && static_cast<int>(events.size())-1==fail) throw std::runtime_error("native history failure");
	}
};
thread_local Environment *active=nullptr;
struct UndoHistory {
	Environment *environment;
	std::vector<Step> steps;
	int save=-1,detach=-1,current=0;
	int SavePoint() const noexcept{return save;}
	int DetachPoint() const noexcept{return detach;}
	int Current() const noexcept{return current;}
	int Actions() const noexcept{return static_cast<int>(steps.size());}
	int Type(int index) const noexcept{return steps[index].type;}
	Sci::Position Position(int index) const noexcept{return steps[index].position;}
	Sci::Position Length(int index) const noexcept{return steps[index].length;}
	void SetCurrent(int index,Sci::Position length) {
		environment->Record(2,index,length);
		if(index<0 || index>Actions()) throw std::runtime_error("native current rejected");
		current=index;
	}
	Sci::Position Delta(int index) const noexcept {
		Sci::Position result=0;
		for(int i=0;i<index;++i) {
			const auto kind=static_cast<ActionType>(steps[i].type&~coalesceFlag);
			if(kind==ActionType::insert) result+=steps[i].length;
			if(kind==ActionType::remove) result-=steps[i].length;
		}
		return result;
	}
	void DeleteUndoHistory(){environment->Record(3);steps.clear();save=detach=-1;current=0;}
	bool CanUndo() const noexcept{return current>0;}
};
struct ChangeHistory {
	Environment *environment=active;
	Sci::Position length;
	int id=environment->next++;
	explicit ChangeHistory(Sci::Position initial):length(initial){environment->Record(0,initial,0,false,false,id);}
	~ChangeHistory(){environment->Record(1,length,0,false,false,id,false);}
	void Insert(Sci::Position position,Sci::Position count,bool collect,bool before){length+=count;environment->Record(4,position,count,collect,before,id);}
	void DeleteRangeSavingHistory(Sci::Position position,Sci::Position count,bool before,bool after){length-=count;environment->Record(5,position,count,before,after,id);}
	void Check(){environment->Record(6,0,0,false,false,id);}
	void StartReversion(){environment->Record(7,0,0,false,false,id);}
	void DeleteRange(Sci::Position position,Sci::Position count,bool before){length-=count;environment->Record(8,position,count,before,false,id);}
	void UndoDeleteStep(Sci::Position position,Sci::Position count,bool after){length+=count;environment->Record(9,position,count,after,false,id);}
	Sci::Position Length() const noexcept{return length+environment->mismatch;}
};
struct Base {
	Environment environment;
	std::unique_ptr<UndoHistory> uh=std::make_unique<UndoHistory>(UndoHistory{&environment,{}});
	std::unique_ptr<ChangeHistory> changeHistory;
	Sci::Position Length() const noexcept{return 100;}
	void Initialize(int count,int pattern,int save,int detach,int current,bool history) {
		active=&environment;
		for(int index=0;index<count;++index) {
			const int type=(index+pattern)%3 | (pattern&1 ? coalesceFlag:0);
			uh->steps.push_back({type,index,1+((pattern+index)%3)});
		}
		uh->save=save;uh->detach=detach;uh->current=current;
		if(history) changeHistory=std::make_unique<ChangeHistory>(100);
		environment.events.clear();environment.next=1;
	}
	bool Equal(const Base &other) const {
		return environment.events==other.environment.events && uh->steps.size()==other.uh->steps.size() && uh->current==other.uh->current &&
			uh->save==other.uh->save && uh->detach==other.uh->detach && (changeHistory!=nullptr)==(other.changeHistory!=nullptr) &&
			(!changeHistory || (changeHistory->length==other.changeHistory->length && changeHistory->id==other.changeHistory->id));
	}
};
namespace Original {
struct CellBuffer:Base {void SetUndoCurrent(int action);void ChangeHistorySet(bool set);};
#include "notex_reference_cell_history.inc"
}
namespace Port {
struct CellBuffer:Base {void SetUndoCurrent(int action);void ChangeHistorySet(bool set);};
#include "notex_cell_history_adapter.inc"
}

bool Restore()
{
	for(int count=0;count<9;++count) for(int pattern=0;pattern<16;++pattern) for(int save:{-1,0,count/2,count}) for(int detach:{-1,0,count/2,count}) {
		for(int current=0;current<=count;++current) for(int failure:{-1,0,3,7,15}) {
			Original::CellBuffer first;Port::CellBuffer second;
			first.Initialize(count,pattern,save,detach,current,true);second.Initialize(count,pattern,save,detach,current,true);
			first.environment.fail=second.environment.fail=failure;
			std::string errorA,errorB;
			try{Original::RestoreChangeHistory(first.uh.get(),first.changeHistory.get());}catch(const std::exception &error){errorA=error.what();}
			try{Port::RestoreChangeHistory(second.uh.get(),second.changeHistory.get());}catch(const std::exception &error){errorB=error.what();}
			if(errorA!=errorB || !first.Equal(second)) return false;
		}
	}
	return true;
}
bool Current()
{
	for(int count=0;count<9;++count) for(int pattern=0;pattern<8;++pattern) for(int save:{-1,0,count/2,count}) for(int detach:{-1,0,count/2,count}) {
		for(int current:{-1,0,count/2,count,count+1}) for(bool history:{false,true}) for(bool mismatch:{false,true}) for(int failure:{-1,0,3,7,15}) {
			Original::CellBuffer first;Port::CellBuffer second;
			first.Initialize(count,pattern,save,detach,0,history);second.Initialize(count,pattern,save,detach,0,history);
			first.environment.fail=second.environment.fail=failure;
			first.environment.mismatch=second.environment.mismatch=mismatch;
			std::string errorA,errorB;
			active=&first.environment;
			try{first.SetUndoCurrent(current);}catch(const std::exception &error){errorA=error.what();}
			active=&second.environment;
			try{second.SetUndoCurrent(current);}catch(const std::exception &error){errorB=error.what();}
			if(errorA!=errorB || !first.Equal(second)) {
				std::fprintf(stderr,"cell undo-current mismatch count=%d pattern=%d save=%d detach=%d current=%d history=%d mismatch=%d fail=%d\n",count,pattern,save,detach,current,history,mismatch,failure);return false;
			}
		}
	}
	return true;
}
bool Enable()
{
	for(bool history:{false,true}) for(int current:{0,1}) for(bool enable:{false,true}) for(int failure=-1;failure<4;++failure) {
		Original::CellBuffer first;Port::CellBuffer second;
		first.Initialize(2,0,-1,-1,current,history);second.Initialize(2,0,-1,-1,current,history);
		first.environment.fail=second.environment.fail=failure;
		std::string errorA,errorB;
		active=&first.environment;try{first.ChangeHistorySet(enable);}catch(const std::exception &error){errorA=error.what();}
		active=&second.environment;try{second.ChangeHistorySet(enable);}catch(const std::exception &error){errorB=error.what();}
		if(errorA!=errorB || !first.Equal(second)) return false;
	}
	return true;
}
}
extern "C" bool notex_compare_cell_history_reference()
{
	if(!Restore() || !Current() || !Enable()) {std::fputs("CellBuffer history reconstruction comparison failed\n",stderr);return false;}
	std::puts("PASS original CellBuffer history replay/reversion, undo-current validation, lifetime and native failures");return true;
}
