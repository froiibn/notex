#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <numeric>
#include <vector>
namespace NotexEditorSortReference{
struct Record{std::array<ptrdiff_t,4>keys;size_t identity;};
extern "C" void notex_editor_sort_reference(Record*,size_t,bool)noexcept;
uint64_t next(uint64_t&state){state^=state<<13;state^=state>>7;state^=state<<17;return state;}
bool Compare(){uint64_t random=0x65f16eabcc331a7dULL;size_t cases=0;const auto less=[](const Record&a,const Record&b){return a.keys<b.keys;};
 for(size_t size:{0,1,2,3,15,16,17,31,32,33,40,41,64,65,127,128,255,256,1024})for(int seed=0;seed<200;++seed)for(bool heap:{false,true}){
  std::vector<Record>expected;for(size_t i=0;i<size;++i){Record record{{0,0,0,0},i};for(auto&key:record.keys)key=static_cast<ptrdiff_t>(next(random)%(1+seed%7));if(seed%13==0)record.keys={0,0,0,0};if(seed%13==1)record.keys={static_cast<ptrdiff_t>(i/3),0,0,0};if(seed%13==2)record.keys={static_cast<ptrdiff_t>((size-i)/3),0,0,0};if(seed%13==3)record.keys={static_cast<ptrdiff_t>(std::min(i,size-i)),0,0,0};if(seed%13==4)record.keys={static_cast<ptrdiff_t>(i%2?size-i:i),0,0,0};expected.push_back(record);}
  auto actual=expected;if(heap){std::make_heap(expected.begin(),expected.end(),less);std::sort_heap(expected.begin(),expected.end(),less);}else std::sort(expected.begin(),expected.end(),less);
  notex_editor_sort_reference(actual.data(),actual.size(),heap);
  for(size_t i=0;i<size;++i)if(expected[i].identity!=actual[i].identity||expected[i].keys!=actual[i].keys){std::fprintf(stderr,"selection sort permutation mismatch size=%zu seed=%d heap=%d at=%zu expectedID=%zu actualID=%zu\n",size,seed,heap,i,expected[i].identity,actual[i].identity);
  return false;
  }++cases;
 }
 std::printf("PASS native selection sort identities: %zu GCC/MSVC median/partition/insertion/heap/duplicate cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_sort_reference(){return NotexEditorSortReference::Compare();}
