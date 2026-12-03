#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <vector>
#include "scintilla_ffi_exceptions.h"
namespace Sci{using Line=ptrdiff_t;}
extern "C" int notex_fold_level_after_removal(int,int,bool)noexcept;
extern "C" ptrdiff_t notex_fold_level_parent(const int*,size_t,const int*,size_t,ptrdiff_t)noexcept;
namespace NotexLineStorageFixture{
using Line=ptrdiff_t;
static std::vector<int>trace;static int event=0,failAt=0;
void Touch(int op){trace.push_back(op);if(++event==failAt)throw std::runtime_error("marker storage fault");}
struct MarkerHandleSet{int count=0;MarkerHandleSet(){Touch(1);}~MarkerHandleSet(){trace.push_back(2);}void CombineWith(MarkerHandleSet*other){Touch(3);count+=other->count;other->count=0;}bool InsertHandle(int,int){Touch(4);++count;return true;}bool RemoveNumber(int,bool all){Touch(5);if(all)count=0;else --count;return true;}bool Empty()const noexcept{return count==0;}void RemoveHandle(int){Touch(6);--count;}};
using MarkerStorage=std::vector<std::unique_ptr<MarkerHandleSet>>;
struct Context{MarkerStorage&slots;std::exception_ptr failure;};
Context&GetContext(void*state)noexcept{return *static_cast<Context*>(state);}
template<class Action>bool Edit(void*state,Action action)noexcept{auto&c=GetContext(state);return GuardEngineCallback(c.failure,false,[&]{action(c.slots);return true;});}
namespace Original{
#include "notex_reference_marker_slot_control.inc"
}
namespace Port{
#include "notex_marker_slot_control_methods.inc"
}
struct MarkerOutcome{std::vector<int>trace;std::array<int,3>counts;bool complete,changed,failed;};
MarkerOutcome MarkerCase(bool port,int method,bool present,int count,int fault,bool all){trace.clear();failAt=0;event=0;MarkerOutcome out{};
 {MarkerStorage slots(3);if(present){slots[1]=std::make_unique<MarkerHandleSet>();slots[1]->count=count;}slots[2]=std::make_unique<MarkerHandleSet>();slots[2]->count=2;Context c{slots,{}};trace.clear();event=0;failAt=fault;bool changed=false;
  if(port)out.complete=Port::RunSlot(method,&c,1,7,3,all,&changed);
  else switch(method){case 0:out.complete=Original::Merge(&c,1);break;case 1:out.complete=Original::Insert(&c,1,7,3);break;case 2:out.complete=Original::RemoveNumber(&c,1,3,all,&changed);break;default:out.complete=Original::RemoveHandle(&c,1,7);break;}
  failAt=0;out.changed=changed;out.failed=static_cast<bool>(c.failure);for(size_t i=0;i<3;++i)out.counts[i]=slots[i]?slots[i]->count:-100;
 }out.trace=trace;return out;
}
struct Levels{std::vector<int>v;ptrdiff_t gap=0;bool fail=false;ptrdiff_t Length()const noexcept{return static_cast<ptrdiff_t>(v.size());}ptrdiff_t GapPosition()const noexcept{return gap;}int&operator[](ptrdiff_t i){return v[i];}const int&operator[](ptrdiff_t i)const{return v[i];}void Delete(ptrdiff_t line){if(fail)throw std::runtime_error("level delete failure");v.erase(v.begin()+line);if(gap>Length())gap=Length();}const int*ElementPointer(ptrdiff_t p)const noexcept{return v.data()+p;}};
namespace BeforeLevel{struct LineLevels{Levels levels;void RemoveLine(ptrdiff_t);ptrdiff_t GetFoldParent(ptrdiff_t)const noexcept;};
#include "notex_reference_before_line_level_control.inc"
}
namespace PortLevel{struct LineLevels{Levels levels;void RemoveLine(ptrdiff_t);ptrdiff_t GetFoldParent(ptrdiff_t)const noexcept;};
#include "notex_line_level_control_methods.inc"
}
extern "C" bool notex_compare_line_storage_control_reference(){size_t cases=0;
 for(int method=0;method<4;++method)for(bool present:{false,true})for(int count:{0,1,3})for(int fault=0;fault<10;++fault)for(bool all:{false,true}){
  if(method>=2&&!present)continue;
  const auto a=MarkerCase(false,method,present,count,fault,all);
  const auto b=MarkerCase(true,method,present,count,fault,all);
  if(a.trace!=b.trace||a.counts!=b.counts||a.complete!=b.complete||a.changed!=b.changed||a.failed!=b.failed)return false;
  ++cases;
 }
 uint64_t random=1993;
 for(int count=0;count<40;++count)for(int gap=0;gap<=count;++gap)for(int line=-2;line<count+3;++line)for(bool fail:{false,true}){
  BeforeLevel::LineLevels a;PortLevel::LineLevels b;a.levels.gap=b.levels.gap=gap;a.levels.fail=b.levels.fail=fail;
  for(int i=0;i<count;++i){random=random*6364136223846793005ULL+1442695040888963407ULL;const int value=0x400+(static_cast<int>(random>>32)&0x3fff);a.levels.v.push_back(value);b.levels.v.push_back(value);}
  if(a.GetFoldParent(line)!=b.GetFoldParent(line))return false;
  bool ae=false,be=false;
  try{a.RemoveLine(line);
  }catch(const std::runtime_error&){ae=true;
  }try{b.RemoveLine(line);
  }catch(const std::runtime_error&){be=true;
  }
  if(ae!=be||a.levels.v!=b.levels.v)return false;
  ++cases;
 }
 std::printf("Line marker/level original-adapter fault/state differential passed: %zu cases\n",cases);return true;}
}
