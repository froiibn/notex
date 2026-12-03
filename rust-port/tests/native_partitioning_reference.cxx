#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#define PLATFORM_ASSERT(value) ((void)0)
#define CHECK_CORRECTNESS
#define private public
#define protected public
#define Scintilla NotexOriginalPartitioning
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#undef Scintilla
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#define Scintilla NotexPortPartitioning
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#undef Scintilla
#undef protected
#undef private
namespace {
template<class T>auto Snapshot(const T &v){return std::make_tuple(v.stepPartition,v.stepLength,v.body.lengthBody,v.body.part1Length,v.body.gapLength,v.body.growSize,v.body.body);}
template<class T>bool Run(uint32_t seed){NotexOriginalPartitioning::Internal::Partitioning<T> a;NotexPortPartitioning::Internal::Partitioning<T> b;static_assert(sizeof(a)==sizeof(b)&&alignof(decltype(a))==alignof(decltype(b)));
	for(int step=0;step<600;++step){seed=seed*1664525+1013904223;const int op=seed%9;const T partitions=a.Partitions();const T partition=static_cast<T>((seed>>8)%static_cast<uint32_t>(partitions));const T delta=static_cast<T>((seed>>16)%9);
	 auto apply=[&](auto &v){switch(op){
	  case 0:v.InsertText(partition,delta);break;
	  case 1:{const T value=v.PositionFromPartition(partition);v.InsertPartition(partition+1,value);break;}
	  case 2:{const T value=v.PositionFromPartition(partition);const T values[]={value,value,value};v.InsertPartitions(partition+1,values,delta%4);break;}
	  case 3:{const ptrdiff_t value=v.PositionFromPartition(partition);const ptrdiff_t values[]={value,value,value};v.InsertPartitionsWithCast(partition+1,values,delta%4);break;}
	  case 4:if(partitions>1)v.RemovePartition(partition+1);break;
	  case 5:v.SetPartitionStartPosition(partition,v.PositionFromPartition(partition));break;
	  case 6:if((seed&0x800)==0)v.DeleteAll();break;
	  case 7:v.ReAllocate(partitions+delta);break;
	  case 8:if(partition>0)v.InsertText(partition,-std::min<T>(delta,v.PositionFromPartition(partition)-v.PositionFromPartition(partition-1)));break;
	 }};
	 apply(a);apply(b);if(Snapshot(a)!=Snapshot(b)){std::fprintf(stderr,"partition state mismatch seed=%u step=%d op=%d\n",seed,step,op);return false;}
	 if(a.Partitions()!=b.Partitions()||a.Length()!=b.Length())return false;
	 for(T p=-2;p<=a.Partitions()+1;++p)if(a.PositionFromPartition(p)!=b.PositionFromPartition(p))return false;
	 for(int i=0;i<25;++i){const T pos=static_cast<T>((static_cast<int64_t>(a.Length())+8)*i/24-4);if(a.PartitionFromPosition(pos)!=b.PartitionFromPosition(pos)){std::fprintf(stderr,"partition search mismatch seed=%u pos=%lld\n",seed,(long long)pos);return false;}}
	 std::string errorA,errorB;try{a.Check();}catch(const std::exception &e){errorA=e.what();}try{b.Check();}catch(const std::exception &e){errorB=e.what();}if(errorA!=errorB)return false;
	}
	return true;
}
}
extern "C" bool notex_compare_partitioning_reference(){for(uint32_t seed=1;seed<=128;++seed)if(!Run<int32_t>(seed)||!Run<ptrdiff_t>(seed))return false;std::puts("Partitioning original differential passed: 153600 stateful operations, 32/64-bit position stores and boundary searches");return true;}
