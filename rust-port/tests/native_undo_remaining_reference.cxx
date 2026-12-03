#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <new>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Debugging.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "SparseVector.h"
#include "ChangeHistory.h"
#include "CellBuffer.h"
#include "UndoHistory.h"
#include "NotexOriginalUndoHistory.h"
using namespace Scintilla::Internal;
#ifdef NOTEX_UNDO_REMAINING_ALLOCATIONS
namespace UndoRemainingAllocator{thread_local bool armed=false;thread_local int target=0,calls=0;void arm(int at){target=at;calls=0;armed=true;}int disarm(){armed=false;return calls;}}
void*operator new(std::size_t size){if(UndoRemainingAllocator::armed&&UndoRemainingAllocator::calls++==UndoRemainingAllocator::target)throw std::bad_alloc();if(void*p=std::malloc(size?size:1))return p;throw std::bad_alloc();}
void operator delete(void*p)noexcept{std::free(p);}void operator delete(void*p,std::size_t)noexcept{std::free(p);}
void*operator new[](std::size_t size){return ::operator new(size);}void operator delete[](void*p)noexcept{std::free(p);}void operator delete[](void*p,std::size_t)noexcept{std::free(p);}
#endif
namespace{
template<class H>std::vector<intptr_t>snapshot(H&h){return {h.Current(),h.Actions(),h.SavePoint(),h.DetachPoint(),h.UndoSequenceDepth(),h.AfterUndoSequenceStart(),h.IsSavePoint(),h.BeforeSavePoint(),h.PreviousBeforeSavePoint(),h.BeforeReachableSavePoint(),h.AfterSavePoint(),h.AfterDetachPoint(),h.AfterOrAtDetachPoint(),h.TentativePoint(),h.TentativeActive(),h.TentativeSteps(),h.CanUndo(),h.CanRedo(),h.StartUndo(),h.StartRedo()};}
bool same(NotexOriginalUndoHistory&a,UndoHistory&b,unsigned seed,unsigned step){
 if(snapshot(a)!=snapshot(b)){std::fprintf(stderr,"undo state seed%u step%u\n",seed,step);return false;}
 for(int index=0;index<a.Actions();index++)if(a.Type(index)!=b.Type(index)||a.Position(index)!=b.Position(index)||a.Length(index)!=b.Length(index)||a.Text(index)!=b.Text(index)){std::fprintf(stderr,"undo metadata/text seed%u step%u action%d\n",seed,step,index);return false;}
 for(int index=a.Actions()-1;index>=0;index--)if(a.Text(index)!=b.Text(index))return false;
 for(int action=0;action<=a.Actions();action++)if(a.Delta(action)!=b.Delta(action))return false;
 for(int length:{-1,0,3,15,64,512})if(a.Validate(length)!=b.Validate(length))return false;
 return true;
}
bool sameAction(const Action&a,const Action&b){return a.at==b.at&&a.mayCoalesce==b.mayCoalesce&&a.position==b.position&&a.lenData==b.lenData&&std::string_view(a.data?a.data:"",a.lenData)==std::string_view(b.data?b.data:"",b.lenData);}
unsigned next(unsigned&state){state=state*1664525u+1013904223u;return state;}
#ifdef NOTEX_UNDO_REMAINING_ALLOCATIONS
int allocationGate(){
 for(int at=0;at<4;at++){
  bool ea=false,eb=false;std::unique_ptr<NotexOriginalUndoHistory>a;std::unique_ptr<UndoHistory>b;UndoRemainingAllocator::arm(at);try{a=std::make_unique<NotexOriginalUndoHistory>();}catch(const std::bad_alloc&){ea=true;}const int ca=UndoRemainingAllocator::disarm();UndoRemainingAllocator::arm(at);try{b=std::make_unique<UndoHistory>();}catch(const std::bad_alloc&){eb=true;}const int cb=UndoRemainingAllocator::disarm();if(ea!=eb||ca!=cb)return 20;
 }
 for(int profile=0;profile<4;profile++)for(int at=0;at<12;at++){
  NotexOriginalUndoHistory a;UndoHistory b;const size_t length=profile%2?512:32;const intptr_t position=profile%2?10000:3;const std::string payload(length,'z');if(profile>=2){bool flag=false;a.AppendAction(ActionType::insert,0,"abc",3,flag,false);b.AppendAction(ActionType::insert,0,"abc",3,flag,false);}
  bool ea=false,eb=false,sa=false,sb=false;UndoRemainingAllocator::arm(at);try{a.AppendAction(ActionType::insert,position,payload.data(),payload.size(),sa,true);}catch(const std::bad_alloc&){ea=true;}const int ca=UndoRemainingAllocator::disarm();UndoRemainingAllocator::arm(at);try{b.AppendAction(ActionType::insert,position,payload.data(),payload.size(),sb,true);}catch(const std::bad_alloc&){eb=true;}const int cb=UndoRemainingAllocator::disarm();if(ea!=eb||ca!=cb||sa!=sb||snapshot(a)!=snapshot(b)){std::fprintf(stderr,"undo allocation profile%d fail%d raised%d/%d calls%d/%d\n",profile,at,ea,eb,ca,cb);return 21;}if(!ea&&!same(a,b,999,profile))return 22;
 }
 std::puts("UndoHistory original/Rust: 52 constructor/append allocation-failure schedules passed");return 0;
}
#endif
}
extern "C" int notex_compare_undo_remaining_reference(){
 static_assert(SizeMax{}.size==1&&SizeMax{}.maxValue==255);size_t count=0;
 for(unsigned seed=0;seed<128;seed++){
  NotexOriginalUndoHistory a;UndoHistory b;unsigned random=seed+17;
  for(unsigned step=0;step<192;step++){
   const unsigned value=next(random);const unsigned op=value%20;
   if(op<7){const auto type=static_cast<ActionType>(op%3);const intptr_t length=type==ActionType::container?0:1+(value>>8)%5;const intptr_t position=(value>>13)%96;const std::string data(static_cast<size_t>(length),char(32+(value>>21)%80));bool sa=false,sb=false;const char*pa=a.AppendAction(type,position,data.data(),length,sa,(value&0x80)!=0),*pb=b.AppendAction(type,position,data.data(),length,sb,(value&0x80)!=0);if(sa!=sb||std::string_view(pa?pa:"",length)!=std::string_view(pb?pb:"",length))return 1;}
   else switch(op){
    case 7:if(a.UndoSequenceDepth()<3){a.BeginUndoAction(value&128);b.BeginUndoAction(value&128);}break;
    case 8:if(a.UndoSequenceDepth()){a.EndUndoAction();b.EndUndoAction();}break;
    case 9:a.DropUndoSequence();b.DropUndoSequence();break;
    case 10:a.SetSavePoint();b.SetSavePoint();break;
    case 11:{const int point=int((value>>8)%(a.Actions()+4))-2;a.SetSavePoint(point);b.SetSavePoint(point);break;}
    case 12:{const int point=int((value>>8)%(a.Actions()+4))-2;a.SetDetachPoint(point);b.SetDetachPoint(point);break;}
    case 13:a.TentativeStart();b.TentativeStart();break;
    case 14:a.TentativeCommit();b.TentativeCommit();break;
    case 15:if(a.CanUndo()){int steps=a.StartUndo();if(steps!=b.StartUndo())return 2;while(steps--){if(!sameAction(a.GetUndoStep(),b.GetUndoStep()))return 3;a.CompletedUndoStep();b.CompletedUndoStep();}}break;
    case 16:if(a.CanRedo()){int steps=a.StartRedo();if(steps!=b.StartRedo())return 4;while(steps--){if(!sameAction(a.GetRedoStep(),b.GetRedoStep()))return 5;a.CompletedRedoStep();b.CompletedRedoStep();}}break;
    case 17:{const int action=int((value>>8)%(a.Actions()+1));const intptr_t length=(value>>16)%128;bool ta=false,tb=false;try{a.SetCurrent(action,length);}catch(const std::runtime_error&e){ta=std::string(e.what())=="UndoHistory::SetCurrent: invalid undo history.";}try{b.SetCurrent(action,length);}catch(const std::runtime_error&e){tb=std::string(e.what())=="UndoHistory::SetCurrent: invalid undo history.";}if(ta!=tb){std::fprintf(stderr,"SetCurrent exception seed%u step%u action%d length%lld flags%d/%d after%d/%d actions%d/%d\n",seed,step,action,static_cast<long long>(length),ta,tb,a.Current(),b.Current(),a.Actions(),b.Actions());return 6;}break;}
    case 18:a.DeleteUndoHistory();b.DeleteUndoHistory();break;
    case 19:{const int tentative=int((value>>8)%(a.Actions()+3))-1;a.SetTentative(tentative);b.SetTentative(tentative);break;}
   }
   if(!same(a,b,seed,step))return 7;
   count++;
  }
 }
 // Public serialization protocol restores metadata/text before setting current.
 for(unsigned seed=0;seed<128;seed++){
  NotexOriginalUndoHistory a;UndoHistory b;for(int action=0;action<24;action++){const size_t length=(seed+action)%17;const int type=(action%3)|((action+seed)%2?coalesceFlag:0);const std::string text(length,char(1+(action+seed)%254));a.PushUndoActionType(type,action*3);b.PushUndoActionType(type,action*3);a.ChangeLastUndoActionText(length,text.data());b.ChangeLastUndoActionText(length,text.data());if(!same(a,b,seed,200+action))return 8;count++;}
  for(int action=0;action<=a.Actions();action++){bool ta=false,tb=false;try{a.SetCurrent(action,4096);}catch(const std::runtime_error&){ta=true;}try{b.SetCurrent(action,4096);}catch(const std::runtime_error&){tb=true;}if(ta!=tb||!same(a,b,seed,400+action))return 9;count++;if(ta)break;}
 }
 // The scrap cursor guards include unsigned wrap and embedded NULs.
 for(unsigned size=0;size<64;size++)for(unsigned cursor=0;cursor<=size;cursor++){
  NotexOriginalScrapStack a;ScrapStack b;const std::string input(size,'x');a.Push(input.data(),input.size());b.Push(input.data(),input.size());a.SetCurrent(cursor);b.SetCurrent(cursor);
  for(size_t advance:{size_t(0),size_t(1),size_t(9),~size_t(0)}){a.MoveForward(advance);b.MoveForward(advance);a.MoveBack(advance);b.MoveBack(advance);}
  a.SetCurrent(cursor);b.SetCurrent(cursor);const char text[]={'A','\0','Z'};const char*pa=a.Push(text,sizeof(text)),*pb=b.Push(text,sizeof(text));if(std::string_view(pa,sizeof(text))!=std::string_view(pb,sizeof(text)))return 10;for(size_t index=0;index<cursor+sizeof(text);index++)if(*a.TextAt(index)!=*b.TextAt(index))return 11;count++;
 }
 std::printf("UndoHistory original/Rust: %zu mixed history/serialization/scrap cursor cases passed\n",count);
#ifdef NOTEX_UNDO_REMAINING_ALLOCATIONS
 return allocationGate();
#else
 return 0;
#endif
}

