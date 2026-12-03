#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>
#include "../../scintilla/src/Debugging.h"
#include "../../scintilla/src/Position.h"
#define Scintilla NotexSparseVectorPort
#include "SplitVector.h"
#include "Partitioning.h"
#define private public
#include "SparseVector.h"
#undef private
#undef Scintilla
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef SPARSEVECTOR_H
#define Scintilla NotexSparseVectorOriginal
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#define private public
#include "../../scintilla/src/SparseVector.h"
#undef private
#undef Scintilla
namespace NotexSparseVectorFixture{
namespace Original=NotexSparseVectorOriginal::Internal;
namespace Port=NotexSparseVectorPort::Internal;
static_assert(sizeof(Original::SparseVector<int>)==sizeof(Port::SparseVector<int>)&&alignof(Original::SparseVector<int>)==alignof(Port::SparseVector<int>));
static_assert(sizeof(Original::SparseVector<std::unique_ptr<int>>)==sizeof(Port::SparseVector<std::unique_ptr<int>>));
using Event=std::tuple<int,int,int>;
std::vector<Event> events;int fault=-1,construction=0;
struct Tracked{int value=0;Tracked()noexcept{events.emplace_back(0,0,0);}explicit Tracked(int v):value(v){events.emplace_back(1,v,0);}Tracked(const Tracked &other):value(other.value){events.emplace_back(2,value,0);if(construction++==fault)throw std::runtime_error("typed construction");}Tracked(Tracked &&other)noexcept(false):value(other.value){events.emplace_back(3,value,0);if(construction++==fault)throw std::runtime_error("typed construction");other.value=0;}Tracked &operator=(const Tracked &other)noexcept{events.emplace_back(4,value,other.value);value=other.value;return *this;}Tracked &operator=(Tracked &&other)noexcept{events.emplace_back(5,value,other.value);value=other.value;other.value=0;return *this;}~Tracked(){events.emplace_back(6,value,0);}bool operator==(const Tracked &b)const{events.emplace_back(7,value,b.value);return value==b.value;}bool operator!=(const Tracked &b)const{events.emplace_back(8,value,b.value);return value!=b.value;}};
int Value(int v){return v;}int Value(const Tracked &v){return v.value;}int Value(const std::unique_ptr<int> &v){return v?*v:0;}
template<class T>T Make(int value){if constexpr(std::is_same_v<T,std::unique_ptr<int>>)return value?std::make_unique<int>(value):nullptr;else return T(value);}
template<class S>std::vector<ptrdiff_t> Snapshot(const S &v){std::vector<ptrdiff_t> out={v.Length(),v.Elements()};for(ptrdiff_t i=0;i<=v.Elements();++i)out.push_back(v.PositionOfElement(i));std::vector<const void *> addresses;for(ptrdiff_t pos=-1;pos<=v.Length();++pos){const auto &value=v.ValueAt(pos);out.push_back(Value(value));const void *address=std::addressof(value);auto found=std::find(addresses.begin(),addresses.end(),address);out.push_back(found==addresses.end()?static_cast<ptrdiff_t>(addresses.size()):found-addresses.begin());if(found==addresses.end())addresses.push_back(address);out.push_back(v.ElementFromPosition(pos));out.push_back(v.PositionNext(pos));if(pos<v.Length())out.push_back(v.IndexAfter(pos));}return out;}
struct Result{std::vector<Event> events;std::vector<ptrdiff_t> state;std::vector<int> extracted;std::string error;bool operator==(const Result &b)const{return events==b.events&&state==b.state&&extracted==b.extracted&&error==b.error;}};
template<template<class>class V,class T>Result Run(uint32_t seed,size_t steps,int failing){Result r;events.clear();fault=failing;construction=0;{
 V<T> v;auto next=[&](){seed=seed*1664525+1013904223;return seed;};
 try{for(size_t step=0;step<steps;++step){const auto action=next()%8;const ptrdiff_t length=v.Length();const ptrdiff_t pos=static_cast<ptrdiff_t>(next()%static_cast<uint32_t>(length+1));switch(action){
 case 0:{auto value=Make<T>(next()%17);v.SetValueAt(pos,std::move(value));break;}
 case 1:v.SetValueAt(pos,Make<T>(0));break;
 case 2:if(length<80)v.InsertSpace(pos,1+next()%7);break;
 case 3:if(length>0){const ptrdiff_t at=pos==length?pos-1:pos;v.DeletePosition(at);}break;
 case 4:{const ptrdiff_t amount=pos<length?static_cast<ptrdiff_t>(next()%static_cast<uint32_t>(length-pos+1)):0;v.DeleteRange(pos,amount);break;}
 case 5:{const ptrdiff_t index=next()%static_cast<uint32_t>(v.Elements()+1);const ptrdiff_t at=v.PositionOfElement(index);auto value=v.Extract(at);r.extracted.push_back(Value(value));break;}
 case 6:if(step%41==0)v.DeleteAll();break;
 case 7:if constexpr(std::is_copy_assignable_v<T>){auto value=Make<T>(next()%17);v.SetValueAt(pos,value);}break;
 }v.Check();const auto state=Snapshot(v);r.state.insert(r.state.end(),state.begin(),state.end());}}
 catch(const std::exception &e){r.error=e.what();const auto state=Snapshot(v);r.state.insert(r.state.end(),state.begin(),state.end());}
 }r.events=events;return r;}
bool LargeAndChecks(){Original::SparseVector<int>a;Port::SparseVector<int>b;const ptrdiff_t big=ptrdiff_t(1)<<35;
 const auto same=[&](){if(a.Length()!=b.Length()||a.Elements()!=b.Elements())return false;for(ptrdiff_t i=0;i<=a.Elements();++i)if(a.PositionOfElement(i)!=b.PositionOfElement(i))return false;for(ptrdiff_t probe:{ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(3),big/8,big/4,big/2,a.Length()}){probe=std::min(probe,a.Length());if(a.ValueAt(probe)!=b.ValueAt(probe)||a.ElementFromPosition(probe)!=b.ElementFromPosition(probe)||a.PositionNext(probe)!=b.PositionNext(probe))return false;if(probe<a.Length()&&a.IndexAfter(probe)!=b.IndexAfter(probe))return false;}a.Check();b.Check();return true;};
 a.InsertSpace(0,big);b.InsertSpace(0,big);if(!same())return false;for(auto pair:{std::pair{ptrdiff_t(0),11},std::pair{big/2,22},std::pair{big,33}}){a.SetValueAt(pair.first,pair.second);b.SetValueAt(pair.first,pair.second);if(!same())return false;}a.InsertSpace(0,4);b.InsertSpace(0,4);if(!same())return false;a.DeleteRange(big/4,big/3);b.DeleteRange(big/4,big/3);if(!same())return false;a.DeletePosition(0);b.DeletePosition(0);if(!same())return false;if(a.Extract(3)!=b.Extract(3)||!same())return false;a.DeleteRange(0,a.Length());b.DeleteRange(0,b.Length());if(!same())return false;
 // Only file-unique template namespaces expose these fields, preserving ODR
 // with production/private template definitions in the combined harness.
 a.values.InsertEmpty(0,1);b.values.InsertEmpty(0,1);std::string ae,be;try{a.Check();}catch(const std::exception &e){ae=e.what();}try{b.Check();}catch(const std::exception &e){be=e.what();}
#ifdef CHECK_CORRECTNESS
 if(ae!="SparseVector: Partitions and values different lengths.")return false;
#endif
 return ae==be;
}
extern "C" bool notex_compare_sparse_vector_reference(){size_t cases=0;if(!LargeAndChecks())return false;++cases;for(uint32_t seed=1;seed<=24;++seed){if(!(Run<Original::SparseVector,int>(seed,2000,-1)==Run<Port::SparseVector,int>(seed,2000,-1))){std::fprintf(stderr,"sparse integer sequence mismatch seed=%u\n",seed);return false;}++cases;if(!(Run<Original::SparseVector,std::unique_ptr<int>>(seed,1000,-1)==Run<Port::SparseVector,std::unique_ptr<int>>(seed,1000,-1))){std::fprintf(stderr,"sparse unique ownership mismatch seed=%u\n",seed);return false;}++cases;}
 for(uint32_t seed=1;seed<=8;++seed)for(int failing=-1;failing<120;++failing){if(!(Run<Original::SparseVector,Tracked>(seed,180,failing)==Run<Port::SparseVector,Tracked>(seed,180,failing))){std::fprintf(stderr,"sparse typed lifetime/fault mismatch seed=%u fault=%d\n",seed,failing);return false;}++cases;}
 std::printf("SparseVector full state/ownership original differential passed: %zu sequences\n",cases);return true;}
}


