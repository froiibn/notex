#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>
#include "scintilla_ffi_exceptions.h"
namespace Sci{using Position=ptrdiff_t;}
namespace NotexUndoAppendFixture{
#include "notex_undo_append_control_types.inc"
static std::vector<int>trace;static int event=0,failAt=0;
void Touch(int op){trace.push_back(op);if(++event==failAt)throw std::runtime_error("undo action storage fault");}
enum class ActionType:unsigned char{insert,remove,container};
struct Type{ActionType at;bool mayCoalesce;};
struct Record{ptrdiff_t pos=0,len=0;};
struct UndoActions{std::vector<Type>types;std::vector<Record>records;ptrdiff_t SSize()const noexcept{return types.size();}ptrdiff_t Position(int i)const noexcept{return records[i].pos;}ptrdiff_t Length(int i)const noexcept{return records[i].len;}void PushBack(){Touch(1);types.push_back({ActionType::insert,false});records.push_back({});}void Truncate(size_t n){Touch(2);types.resize(n);records.resize(n);}void Create(size_t i,ActionType type,ptrdiff_t pos,ptrdiff_t len,bool coalesce){Touch(3);types[i]={type,coalesce};Touch(4);records[i].pos=pos;Touch(5);records[i].len=len;}};
struct ScrapStack{std::string text;const char*Push(const char*data,size_t len){Touch(6);const auto offset=text.size();text.append(data,len);return text.data()+offset;}};
HistoryActions History(const UndoActions&a)noexcept{return{&a,[](const void*p,int i)noexcept->ActionFlags{const auto x=static_cast<const UndoActions*>(p)->types[i];return{static_cast<uint8_t>(x.at),x.mayCoalesce};},[](const void*p,int i)noexcept{return static_cast<const UndoActions*>(p)->Position(i);},[](const void*p,int i)noexcept{return static_cast<const UndoActions*>(p)->Length(i);}};}
#define NOTEX_UNDO_CLASS \
struct UndoHistory{UndoActions actions;int currentAction=0,savePoint=0,tentativePoint=-1,undoSequenceDepth=0;std::optional<int>detach;std::unique_ptr<ScrapStack>scraps=std::make_unique<ScrapStack>();int PreviousAction()const noexcept{return currentAction-1;}const char*AppendAction(ActionType,ptrdiff_t,const char*,ptrdiff_t,bool&,bool);};
namespace Before{NOTEX_UNDO_CLASS
#include "notex_reference_before_undo_append_control.inc"
}
namespace Port{NOTEX_UNDO_CLASS
#include "notex_undo_append_control_methods.inc"
}
#undef NOTEX_UNDO_CLASS
template<class H>void Configure(H&h,uint64_t r){const int count=r%7;h.currentAction=(r>>4)%(count+1);h.savePoint=(r>>8)%8-1;h.tentativePoint=(r>>12)&1?h.currentAction:-1;h.undoSequenceDepth=(r>>16)%3;if((r>>18)&1)h.detach=static_cast<int>((r>>20)%8)-1;for(int i=0;i<count;++i){h.actions.types.push_back({static_cast<ActionType>((i+r)%3),static_cast<bool>((r>>i)&1)});h.actions.records.push_back({i*3,1+i%2});}}
template<class A,class B>bool Same(const A&a,const B&b){if(a.currentAction!=b.currentAction||a.savePoint!=b.savePoint||a.tentativePoint!=b.tentativePoint||a.undoSequenceDepth!=b.undoSequenceDepth||a.detach!=b.detach||a.scraps->text!=b.scraps->text||a.actions.types.size()!=b.actions.types.size()||a.actions.records.size()!=b.actions.records.size())return false;for(size_t i=0;i<a.actions.types.size();++i)if(a.actions.types[i].at!=b.actions.types[i].at||a.actions.types[i].mayCoalesce!=b.actions.types[i].mayCoalesce||a.actions.records[i].pos!=b.actions.records[i].pos||a.actions.records[i].len!=b.actions.records[i].len)return false;return true;}
extern "C" bool notex_compare_undo_append_control_reference(){size_t cases=0;uint64_t random=2993;
 for(int sample=0;sample<8192;++sample)for(int fault=0;fault<7;++fault){random=random*6364136223846793005ULL+1442695040888963407ULL;Before::UndoHistory a;Port::UndoHistory b;Configure(a,random);Configure(b,random);const ActionType type=static_cast<ActionType>((random>>29)%3);const ptrdiff_t pos=(random>>33)%20,len=(random>>41)%5;const bool coalesce=(random>>48)&1;bool as=false,bs=false,ae=false,be=false;const char*ar=nullptr,*br=nullptr;failAt=fault;event=0;trace.clear();try{ar=a.AppendAction(type,pos,"abcdefg",len,as,coalesce);}catch(const std::runtime_error&){ae=true;}auto expected=trace;event=0;trace.clear();try{br=b.AppendAction(type,pos,"abcdefg",len,bs,coalesce);}catch(const std::runtime_error&){be=true;}failAt=0;
  if(ae!=be||as!=bs||trace!=expected||!Same(a,b)||(ar==nullptr)!=(br==nullptr)){std::fprintf(stderr,"Undo append mismatch sample=%d fault=%d\n",sample,fault);return false;}if(ar&&br&&std::string(ar,len)!=std::string(br,len))return false;++cases;
 }
 std::printf("Undo append native-adapter exact state/fault differential passed: %zu cases\n",cases);return true;}
}
