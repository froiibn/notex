#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <utility>
#include <vector>
#define PLATFORM_ASSERT(value) ((void)0)
#define Scintilla NotexOriginalSplitVector
#include "../../scintilla/src/SplitVector.h"
#undef Scintilla
#undef SPLITVECTOR_H
#define Scintilla NotexPortSplitVector
#include "../../scintilla/src/SplitVector.h"
#undef Scintilla
namespace {
struct Probe {
	int value=0;static inline std::vector<std::pair<int,int>> *events=nullptr;static inline int fail=-1;
	static void Event(int op,int value){if(events)events->emplace_back(op,value);if(fail==0)throw std::runtime_error("element");if(fail>0)--fail;}
	Probe(){Event(0,0);}explicit Probe(int v):value(v){Event(1,v);}Probe(const Probe &v):value(v.value){Event(2,value);}Probe(Probe &&v):value(v.value){Event(3,value);v.value=-999;}
	Probe &operator=(const Probe &v){Event(4,v.value);value=v.value;return *this;}Probe &operator=(Probe &&v){Event(5,v.value);value=v.value;v.value=-999;return *this;}
};
int Value(int v){return v;}int Value(const Probe &p){return p.value;}
template<class Base>struct Exposed:Base{using Base::GapTo;using Base::RoomFor;using Base::Init;auto Snapshot()const{std::vector<int> values;for(const auto &v:this->body)values.push_back(Value(v));return std::make_tuple(this->lengthBody,this->part1Length,this->gapLength,this->growSize,this->body.size(),this->body.capacity(),values);}};
template<class B>bool RandomRun(uint32_t seed){
	using A=Exposed<NotexOriginalSplitVector::Internal::SplitVector<B>>;using C=Exposed<NotexPortSplitVector::Internal::SplitVector<B>>;
	static_assert(sizeof(A)==sizeof(C)&&alignof(A)==alignof(C));A original;C port;
	std::vector<std::pair<int,int>> callsA,callsB;
	for(int step=0;step<250;++step){seed=seed*1664525+1013904223;const int op=seed%14;const ptrdiff_t length=original.Length();const ptrdiff_t position=(seed>>8)%static_cast<uint32_t>(length+1);const ptrdiff_t count=(seed>>16)%5;
	 auto apply=[&](auto &v){switch(op){
	  case 0:v.Insert(position,B(step));break;
	  case 1:v.InsertValue(position,count,B(step));break;
	  case 2:{B values[5]={B(1),B(2),B(3),B(4),B(5)};v.InsertFromArray(position,values,1,std::min<ptrdiff_t>(count,4));break;}
	  case 3:v.InsertEmpty(position,count);break;
	  case 4:v.EnsureLength(length+count);break;
	  case 5:v.DeleteRange(position,std::min(count,length-position));break;
	  case 6:v.GapTo(position);break;
	  case 7:v.ReAllocate(static_cast<size_t>(length+count+3));break;
	  case 8:v.RangePointer(position,std::min(count,length-position));break;
	  case 9:v.BufferPointer();break;
	  case 10:if(length)v.SetValueAt(position==length?0:position,B(step));break;
	  case 11:v.SetGrowSize(static_cast<size_t>(count+1));v.RoomFor(count);break;
	  case 12:if((seed&0x100)==0)v.DeleteAll();break;
	  case 13:if(length){const ptrdiff_t n=std::min(count,length-position);B values[5];v.GetRange(values,position,n);}break;
	 }};
	 Probe::events=&callsA;apply(original);Probe::events=&callsB;apply(port);Probe::events=nullptr;
	 if(original.Snapshot()!=port.Snapshot()||callsA!=callsB){std::fprintf(stderr,"split vector random mismatch seed=%u step=%d op=%d\n",seed,step,op);return false;}
	 callsA.clear();callsB.clear();
	 for(ptrdiff_t p=-2;p<original.Length()+2;++p)if(Value(original.ValueAt(p))!=Value(port.ValueAt(p)))return false;
	 for(ptrdiff_t p=0;p<original.Length();++p)if(Value(original[p])!=Value(port[p])||Value(*original.ElementPointer(p))!=Value(*port.ElementPointer(p)))return false;
	}
	return true;
}
template<class Base>auto FaultRun(int op,int fail){
	Exposed<Base> v;Probe::events=nullptr;Probe::fail=-1;for(int i=0;i<12;++i)v.Insert(i,Probe(i));v.GapTo(4);
	std::vector<std::pair<int,int>> calls;std::string error;Probe::events=&calls;Probe::fail=fail;
	try{switch(op){case 0:v.GapTo(1);break;case 1:v.GapTo(11);break;case 2:v.ReAllocate(120);break;case 3:v.Insert(3,Probe(77));break;case 4:v.InsertValue(3,5,Probe(77));break;case 5:v.InsertEmpty(3,4);break;case 6:{Probe values[4];v.InsertFromArray(8,values,0,4);break;}case 7:v.DeleteAll();break;case 8:v.BufferPointer();break;}}
	catch(const std::exception &e){error=e.what();}
	Probe::events=nullptr;Probe::fail=-1;return std::make_tuple(v.Snapshot(),calls,error);
}
bool UniqueOwnership(){using A=NotexOriginalSplitVector::Internal::SplitVector<std::unique_ptr<int>>;using B=NotexPortSplitVector::Internal::SplitVector<std::unique_ptr<int>>;A a;B b;for(int i=0;i<64;++i){a.Insert(0,std::make_unique<int>(i));b.Insert(0,std::make_unique<int>(i));}a.InsertEmpty(20,4);b.InsertEmpty(20,4);a.RangePointer(5,40);b.RangePointer(5,40);a.DeleteRange(9,27);b.DeleteRange(9,27);for(ptrdiff_t i=0;i<a.Length();++i){if(bool(a[i])!=bool(b[i]))return false;if(a[i]&&*a[i]!=*b[i])return false;}a.DeleteAll();b.DeleteAll();return a.Length()==b.Length();}
}
extern "C" bool notex_compare_split_vector_reference(){
	for(uint32_t seed=1;seed<=128;++seed)if(!RandomRun<int>(seed)||!RandomRun<Probe>(seed))return false;
	for(int op=0;op<9;++op)for(int fail=-1;fail<150;++fail)if(FaultRun<NotexOriginalSplitVector::Internal::SplitVector<Probe>>(op,fail)!=FaultRun<NotexPortSplitVector::Internal::SplitVector<Probe>>(op,fail)){std::fprintf(stderr,"split vector failure mismatch op=%d fail=%d\n",op,fail);return false;}
	if(!UniqueOwnership())return false;
	std::puts("SplitVector original differential passed: 64000 stateful operations, 1359 fault cases, unique_ptr ownership");
	return true;
}
