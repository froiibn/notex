#include <array>
#include <cstddef>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
#define PLATFORM_ASSERT(value) ((void)0)
namespace NotexCellEditFixture {
enum class ActionType:unsigned char {insert,remove,container};
struct Action {ActionType at=ActionType::insert;Sci::Position position=1;const char *data="XY";Sci::Position lenData=2;};
struct Fixture;
struct Undo {
	Fixture *owner;
	Action step;
	int flags;
	std::string storage;
	const char *AppendAction(ActionType type,Sci::Position position,const char *data,Sci::Position length,bool &start);
	bool BeforeReachableSavePoint() const noexcept {return flags&8;}
	bool AfterOrAtDetachPoint() const noexcept {return flags&16;}
	bool PreviousBeforeSavePoint() const noexcept {return flags&32;}
	bool AfterDetachPoint() const noexcept {return flags&64;}
	bool BeforeSavePoint() const noexcept {return flags&128;}
	bool AfterSavePoint() const noexcept {return flags&256;}
	Action GetUndoStep() const noexcept {return step;}
	Action GetRedoStep() const noexcept {return step;}
	void CompletedUndoStep();void CompletedRedoStep();
};
struct History {
	Fixture *owner;
	void Insert(Sci::Position position,Sci::Position length,bool collect,bool before);
	void DeleteRangeSavingHistory(Sci::Position position,Sci::Position length,bool before,bool detach);
	void StartReversion();void EndReversion();
	void DeleteRange(Sci::Position position,Sci::Position length,bool before);
	void UndoDeleteStep(Sci::Position position,Sci::Position length,bool detach);
};
struct Substance {
	Fixture *owner;
	Sci::Position Length() const noexcept;
	const char *RangePointer(Sci::Position position,Sci::Position length);
};
struct Fixture {
	bool readOnly;
	bool collectingUndo;
	std::unique_ptr<Undo> uh;
	std::unique_ptr<History> changeHistory;
	Substance substance{this};
	std::string bytes="abcd";
	using Event=std::tuple<int,Sci::Position,Sci::Position,bool,bool,std::string,bool,bool>;
	std::vector<Event> events;
	int fail,mutation;
	Fixture(int flags,int failure,int mutation_,int action,Sci::Position length):readOnly(flags&1),collectingUndo(flags&2),
		uh(std::make_unique<Undo>(Undo{this,Action{static_cast<ActionType>(action),1,"XY",length},flags,{}})),fail(failure),mutation(mutation_) {
		if(flags&4) changeHistory=std::make_unique<History>(History{this});
	}
	void Record(int kind,Sci::Position position=0,Sci::Position length=0,bool a=false,bool b=false) {
		events.emplace_back(kind,position,length,a,b,bytes,collectingUndo,changeHistory!=nullptr);
		if(static_cast<int>(events.size())-1==fail) throw std::runtime_error("native injected mutation failure");
	}
	void BasicInsertString(Sci::Position position,const char *data,Sci::Position length) {
		bytes.insert(position,data,length);
		if(mutation==1) collectingUndo=!collectingUndo;
		if(mutation==2) changeHistory.reset();
		Record(4,position,length);
	}
	void BasicDeleteChars(Sci::Position position,Sci::Position length) {
		bytes.erase(position,length);
		if(mutation==1) collectingUndo=!collectingUndo;
		if(mutation==2) changeHistory.reset();
		Record(11,position,length);
	}
};
const char *Undo::AppendAction(ActionType type,Sci::Position position,const char *data,Sci::Position length,bool &start) {
	owner->Record(type==ActionType::insert?3:8,position,length);
	storage.assign(data,length);start=true;return storage.c_str();
}
void Undo::CompletedUndoStep(){owner->Record(18);}
void Undo::CompletedRedoStep(){owner->Record(22);}
void History::Insert(Sci::Position p,Sci::Position n,bool a,bool b){owner->Record(6,p,n,a,b);}
void History::DeleteRangeSavingHistory(Sci::Position p,Sci::Position n,bool a,bool b){owner->Record(10,p,n,a,b);}
void History::StartReversion(){owner->Record(13);}
void History::EndReversion(){owner->Record(21);}
void History::DeleteRange(Sci::Position p,Sci::Position n,bool a){owner->Record(16,p,n,a);}
void History::UndoDeleteStep(Sci::Position p,Sci::Position n,bool a){owner->Record(17,p,n,a);}
Sci::Position Substance::Length() const noexcept{return owner->bytes.size();}
const char *Substance::RangePointer(Sci::Position p,Sci::Position n){owner->Record(7,p,n);return owner->bytes.data()+p;}

namespace Original {
struct CellBuffer:Fixture {
	using Fixture::Fixture;
	const char *InsertString(Sci::Position,const char *,Sci::Position,bool &);
	const char *DeleteChars(Sci::Position,Sci::Position,bool &);
	void PerformUndoStep();void PerformRedoStep();
};
#include "notex_reference_cell_edit.inc"
}
namespace Port {
struct CellBuffer:Fixture {
	using Fixture::Fixture;
	const char *InsertString(Sci::Position,const char *,Sci::Position,bool &);
	const char *DeleteChars(Sci::Position,Sci::Position,bool &);
	void PerformUndoStep();void PerformRedoStep();
};
#include "notex_cell_edit_adapter.inc"
}
extern "C" bool notex_compare_cell_edit_reference()
{
	for(int operation=0;operation<4;++operation) for(int action=0;action<3;++action) for(int flags=0;flags<512;++flags) {
		for(int mutation=0;mutation<3;++mutation) for(int failure=-1;failure<8;++failure) for(int invalid=0;invalid<2;++invalid) {
			if(invalid && (operation!=2 || action!=0)) continue;
			const Sci::Position length=invalid?99:2;
			Original::CellBuffer original(flags,failure,mutation,action,length);
			Port::CellBuffer port(flags,failure,mutation,action,length);
			bool startA=false,startB=false;const char *a=nullptr,*b=nullptr;
			std::string errorA,errorB;
			const auto run=[&](auto &cells,bool &start,const char *&result) {
				switch(operation) {
				case 0:result=cells.InsertString(1,"XY",2,start);break;
				case 1:result=cells.DeleteChars(1,2,start);break;
				case 2:cells.PerformUndoStep();break;
				case 3:cells.PerformRedoStep();break;
				}
			};
			try{run(original,startA,a);}catch(const std::exception &error){errorA=error.what();}
			try{run(port,startB,b);}catch(const std::exception &error){errorB=error.what();}
			if(errorA!=errorB || startA!=startB || (a==nullptr)!=(b==nullptr) ||
				(a && b && std::memcmp(a,b,2)) || original.bytes!=port.bytes || original.events!=port.events ||
				original.collectingUndo!=port.collectingUndo || (original.changeHistory!=nullptr)!=(port.changeHistory!=nullptr)) {
				std::fprintf(stderr,"Cell edit mismatch op=%d action=%d flags=%d mutation=%d failure=%d invalid=%d\n",operation,action,flags,mutation,failure,invalid);
				return false;
			}
		}
	}
	std::puts("PASS original CellBuffer editing/undo/redo, live history flags, mutation ordering and native exceptions");
	return true;
}
} // namespace NotexCellEditFixture
