#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <utility>
#include <vector>
#include "notex_document_boundary_control_abi.h"
namespace Sci{using Position=ptrdiff_t;}using Sci_Position=ptrdiff_t;
#define SCI_METHOD
namespace NotexDocumentBoundaryFixture{
static std::vector<int>events;static int tick=0;static bool throwing=false;
struct Fault{~Fault(){events.push_back(99);}};
struct ElapsedPeriod{int start;ElapsedPeriod()noexcept:start(tick++){events.push_back(2);}double Duration(bool=false)noexcept{events.push_back(4);return static_cast<double>(tick++-start)/1000;}};
struct Duration{ptrdiff_t count=0;double duration=0;void AddSample(ptrdiff_t n,double d)noexcept{events.push_back(5);count=n;duration=d;}};
struct ViewState{int id;explicit ViewState(int v):id(v){}~ViewState(){events.push_back(20+id);}};using ViewStateShared=std::shared_ptr<ViewState>;
enum class ModificationFlags{LexerState};struct DocModification{ModificationFlags flags;ptrdiff_t start,length;DocModification(ModificationFlags f,ptrdiff_t s,ptrdiff_t n,int,const char*,int):flags(f),start(s),length(n){events.push_back(7);}};
#define NOTEX_DOC_BOUNDARY_CLASS \
struct Document{std::map<void*,ViewStateShared>viewData;ptrdiff_t endStyled=17;Duration durationStyleOneByte;ptrdiff_t notifiedStart=0,notifiedLength=0; \
 ptrdiff_t GetEndStyled()const noexcept{events.push_back(1);return endStyled;}void EnsureStyledTo(ptrdiff_t pos){events.push_back(3);tick+=3;if(throwing)throw Fault();endStyled=pos;}void NotifyModified(const DocModification&m){events.push_back(8);notifiedStart=m.start;notifiedLength=m.length;} \
 void StyleToAdjustingLineDuration(ptrdiff_t);void ChangeLexerState(ptrdiff_t,ptrdiff_t);void SetViewState(void*,ViewStateShared);ViewStateShared GetViewState(void*)const noexcept;};
namespace Original{NOTEX_DOC_BOUNDARY_CLASS
#include "notex_reference_document_boundary_control.inc"
}
namespace Port{NOTEX_DOC_BOUNDARY_CLASS
#include "notex_document_boundary_control_adapter.inc"
}
#undef NOTEX_DOC_BOUNDARY_CLASS
extern "C" bool notex_compare_document_boundary_control_reference(){size_t cases=0;
 for(ptrdiff_t start:{-100000,0,1,17,100000})for(ptrdiff_t pos:{-100000,0,1,17,100000})for(bool fail:{false,true}){
  Original::Document a;Port::Document b;a.endStyled=b.endStyled=start;throwing=fail;tick=13;events.clear();bool ae=false,be=false;try{a.StyleToAdjustingLineDuration(pos);}catch(const Fault&){ae=true;}auto expected=events;tick=13;events.clear();try{b.StyleToAdjustingLineDuration(pos);}catch(const Fault&){be=true;}if(ae!=be||events!=expected||a.endStyled!=b.endStyled||a.durationStyleOneByte.count!=b.durationStyleOneByte.count||a.durationStyleOneByte.duration!=b.durationStyleOneByte.duration)return false;throwing=false;
  events.clear();a.ChangeLexerState(start,pos);expected=events;events.clear();b.ChangeLexerState(start,pos);if(events!=expected||a.notifiedStart!=b.notifiedStart||a.notifiedLength!=b.notifiedLength)return false;++cases;
 }
 for(int sample=0;sample<128;++sample){Original::Document a;Port::Document b;
  for(int step=0;step<64;++step){auto*key=reinterpret_cast<void*>(static_cast<uintptr_t>((step*13+sample)%17));const int id=(step+sample)%7;const auto operation=(step+sample)%4;events.clear();
   if(operation==0){a.SetViewState(key,{});}else if(operation==1){a.SetViewState(key,std::make_shared<ViewState>(id));}else if(operation==2){auto owner=std::make_shared<ViewState>(id);a.SetViewState(key,ViewStateShared(owner,nullptr));}else{auto value=a.GetViewState(key);events.push_back(value?value->id+40:-1);}auto expected=events;events.clear();
   if(operation==0){b.SetViewState(key,{});}else if(operation==1){b.SetViewState(key,std::make_shared<ViewState>(id));}else if(operation==2){auto owner=std::make_shared<ViewState>(id);b.SetViewState(key,ViewStateShared(owner,nullptr));}else{auto value=b.GetViewState(key);events.push_back(value?value->id+40:-1);}if(events!=expected||a.viewData.size()!=b.viewData.size())return false;auto ia=a.viewData.begin();auto ib=b.viewData.begin();while(ia!=a.viewData.end()){if(ia->first!=ib->first||ia->second->id!=ib->second->id||ia->second.use_count()!=ib->second.use_count())return false;++ia;++ib;}++cases;
  }
 }
 std::printf("Final Document boundary original order/lifetime differential passed: %zu cases\n",cases);return true;}
}
