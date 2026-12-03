#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <vector>
#include "scintilla_ffi_exceptions.h"
namespace Sci{using Position=ptrdiff_t;}
namespace NotexChangeLogSequenceFixture{
struct Trace {std::array<int,512> values{};size_t size=0;bool operator==(const Trace&o)const{if(size!=o.size)return false;for(size_t i=0;i<size;++i)if(values[i]!=o.values[i])return false;return true;}};
static Trace trace;
static int failAt=0,event=0;
void Note(int op)noexcept{trace.values[trace.size++]=op;}
void Touch(int op){Note(op);if(++event==failAt)throw std::runtime_error("change log operation fault");}
struct EditionCount{int edition,count;};
class EditionSet:public std::vector<EditionCount>{public:EditionSet(){Touch(1);}EditionSet(const EditionSet&o):std::vector<EditionCount>(o){Touch(2);}~EditionSet(){Note(3);}};
using EditionSetOwned=std::unique_ptr<EditionSet>;
struct Run {ptrdiff_t length=8;ptrdiff_t Length()const noexcept{return length;}void DeleteAll(){Touch(10);length=0;}void InsertSpace(ptrdiff_t,ptrdiff_t len){Touch(11);length+=len;}void DeleteRange(ptrdiff_t,ptrdiff_t len){Touch(12);length-=len;}};
struct Sparse {ptrdiff_t length=8;EditionSetOwned value;ptrdiff_t Length()const noexcept{return length;}void DeleteAll(){Touch(20);value.reset();length=0;}void InsertSpace(ptrdiff_t,ptrdiff_t len){Touch(21);length+=len;}void DeleteRange(ptrdiff_t,ptrdiff_t len){Touch(22);value.reset();length-=len;}const EditionSetOwned&ValueAt(ptrdiff_t)const noexcept{Note(23);return value;}void SetValueAt(ptrdiff_t,EditionSetOwned incoming){Touch(24);value=std::move(incoming);}};
struct Stack{void Clear()noexcept{Note(30);}void Check()const noexcept{Note(31);}};
#define NOTEX_LOG_CLASS \
struct ChangeLog{Stack changeStack;Run insertEdition;Sparse deleteEdition; \
 void Clear(ptrdiff_t);void InsertSpace(ptrdiff_t,ptrdiff_t);void DeleteRange(ptrdiff_t,ptrdiff_t);void PushDeletionAt(ptrdiff_t,EditionCount);void InsertFrontDeletionAt(ptrdiff_t,EditionCount);void SaveHistoryForDelete(ptrdiff_t,ptrdiff_t);void DeleteRangeSavingHistory(ptrdiff_t,ptrdiff_t);void Check()const noexcept; \
 ptrdiff_t Length()const noexcept{return insertEdition.Length();} \
 void SaveRange(ptrdiff_t,ptrdiff_t){Touch(32);}void CollapseRange(ptrdiff_t,ptrdiff_t){Touch(33);}void SetSavePoint(){Touch(35);} \
}; \
void EditionSetPush(EditionSet&set,EditionCount ec){Touch(34);if(set.empty()||set.back().edition!=ec.edition)set.push_back(ec);else set.back().count+=ec.count;}
#define NOTEX_HISTORY_CLASS \
struct ChangeHistory{ChangeLog changeLog;std::unique_ptr<ChangeLog>changeLogReversions;void StartReversion();void EndReversion()noexcept;void SetSavePoint();void Check()noexcept;};
namespace Original{
NOTEX_LOG_CLASS
#include "notex_reference_change_log_control_methods.inc"
NOTEX_HISTORY_CLASS
#include "notex_reference_change_reversion_control_methods.inc"
}
namespace Port{
NOTEX_LOG_CLASS
#include "notex_change_log_control_methods.inc"
NOTEX_HISTORY_CLASS
#include "notex_change_reversion_control_methods.inc"
}
#undef NOTEX_LOG_CLASS
#undef NOTEX_HISTORY_CLASS
struct Outcome{Trace trace;bool caught;ptrdiff_t a,b;bool present;std::vector<EditionCount> editions;};
template<class Log>Outcome RunCase(int method,int fault,bool present){
 Outcome out{};trace={};failAt=0;event=0;
 {Log log;if(present){log.deleteEdition.value=std::make_unique<EditionSet>();log.deleteEdition.value->push_back({2,3});}trace={};failAt=fault;event=0;
  try{switch(method){case 0:log.Clear(13);break;case 1:log.InsertSpace(2,3);break;case 2:log.DeleteRange(2,3);break;case 3:log.PushDeletionAt(2,{3,2});break;case 4:log.InsertFrontDeletionAt(2,{3,2});break;case 5:log.SaveHistoryForDelete(2,3);break;default:log.DeleteRangeSavingHistory(2,3);break;}}catch(const std::runtime_error&){out.caught=true;}
  failAt=0;out.a=log.insertEdition.length;out.b=log.deleteEdition.length;out.present=static_cast<bool>(log.deleteEdition.value);if(out.present)out.editions.assign(log.deleteEdition.value->begin(),log.deleteEdition.value->end());
 }out.trace=trace;return out;
}
struct HistoryOutcome{Trace trace;bool caught,present;ptrdiff_t a=0,b=0;};
template<class History>HistoryOutcome RunHistoryCase(int method,int fault,bool present){
 HistoryOutcome out{};trace={};failAt=0;event=0;
 {History h;if(present)h.changeLogReversions=std::make_unique<std::remove_reference_t<decltype(h.changeLog)>>();trace={};failAt=fault;event=0;
  try{if(method==0)h.StartReversion();else if(method==1)h.EndReversion();else h.SetSavePoint();}catch(const std::runtime_error&){out.caught=true;}
  failAt=0;out.present=static_cast<bool>(h.changeLogReversions);if(out.present){out.a=h.changeLogReversions->insertEdition.length;out.b=h.changeLogReversions->deleteEdition.length;}
 }out.trace=trace;return out;
}
extern "C" bool notex_compare_change_log_sequence_reference(){size_t cases=0;
 for(int method=0;method<7;++method)for(int fault=0;fault<16;++fault)for(bool present:{false,true}){
  const auto a=RunCase<Original::ChangeLog>(method,fault,present);const auto b=RunCase<Port::ChangeLog>(method,fault,present);
  bool same=a.trace==b.trace&&a.caught==b.caught&&a.a==b.a&&a.b==b.b&&a.present==b.present&&a.editions.size()==b.editions.size();for(size_t i=0;same&&i<a.editions.size();++i)same=a.editions[i].edition==b.editions[i].edition&&a.editions[i].count==b.editions[i].count;
  if(!same){std::fprintf(stderr,"ChangeLog fault/lifetime mismatch method=%d fault=%d present=%d\n",method,fault,present);return false;}++cases;
 }
 for(int method=0;method<3;++method)for(int fault=0;fault<16;++fault)for(bool present:{false,true}){
  const auto a=RunHistoryCase<Original::ChangeHistory>(method,fault,present);const auto b=RunHistoryCase<Port::ChangeHistory>(method,fault,present);
  if(!(a.trace==b.trace)||a.caught!=b.caught||a.present!=b.present||a.a!=b.a||a.b!=b.b){std::fprintf(stderr,"Reversion fault sequence mismatch method=%d fault=%d present=%d\n",method,fault,present);return false;}++cases;
 }
 std::printf("ChangeLog genuine controller fault/ownership sequence differential passed: %zu cases\n",cases);return true;}
}
