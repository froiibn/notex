#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <limits>
#include <stdexcept>
#include <utility>
#include <vector>
#include "scintilla_ffi_exceptions.h"
namespace NotexScaledControlFixture{
static std::vector<size_t> events;
static size_t allocation_limit=SIZE_MAX;
static bool inject=false;
namespace Native{
using std::exception_ptr;using std::length_error;using std::rethrow_exception;using std::swap;
template<class T>class vector:public std::vector<T>{
 using Base=std::vector<T>;
public:
 vector()=default;
 explicit vector(size_t n):Base(n){}
 void resize(size_t n){events.push_back(n);if(inject&&n>this->size())throw std::bad_alloc();Base::resize(n);}
 void clear()noexcept{events.push_back(SIZE_MAX);Base::clear();}
 size_t max_size()const noexcept{return std::min(allocation_limit,Base::max_size());}
};
}
extern "C" {
struct NativeWidth{size_t size,maxValue;};
NativeWidth notex_scaled_vector_width(size_t)noexcept;
size_t notex_scaled_vector_read(const uint8_t*,size_t)noexcept;
void notex_scaled_vector_write(uint8_t*,size_t,size_t)noexcept;
void notex_scaled_vector_widen(uint8_t*,size_t,size_t,size_t)noexcept;
}
#define std Native
namespace Original{
#include "notex_scaled_vector_control_classes.inc"
#include "notex_reference_scaled_vector_control.inc"
}
namespace Before{
#include "notex_scaled_vector_control_classes.inc"
SizeMax NotexBeforeScaledWidth(size_t value){auto width=notex_scaled_vector_width(value);return {width.size,width.maxValue};}
#include "notex_reference_before_scaled_vector.inc"
}
namespace Port{
#include "notex_scaled_vector_control_classes.inc"
#include "notex_scaled_vector_control_methods.inc"
}
#undef std
template<class A,class B>bool Same(A&a,B&b){if(a.Size()!=b.Size()||a.SizeInBytes()!=b.SizeInBytes())return false;for(size_t i=0;i<a.Size();++i)if(a.ValueAt(i)!=b.ValueAt(i)||a.SignedValueAt(i)!=b.SignedValueAt(i))return false;return true;}
extern "C" bool notex_compare_scaled_vector_control_reference(){
 size_t cases=0;uint64_t random=193;
 for(int sequence=0;sequence<256;++sequence){
  Original::ScaledVector original;Before::ScaledVector before;Port::ScaledVector port;
  for(int step=0;step<512;++step){
   random=random*6364136223846793005ULL+1442695040888963407ULL;
   const auto size=original.Size();const auto choice=size?random%8:0;
   const size_t index=size?(random>>16)%size:0;const size_t length=(random>>32)%128;
   const auto apply=[&](auto&v){switch(choice){case 0:v.ReSize(length);break;case 1:v.Truncate(index);break;case 2:v.Clear();break;case 3:v.PushBack();break;case 4:v.ClearValueAt(index);break;default:v.SetValueAt(index,static_cast<size_t>(random));break;}};
   events.clear();apply(original);events.clear();apply(before);auto expected=events;events.clear();apply(port);
   if(events!=expected||!Same(original,port)||!Same(before,port)){std::fprintf(stderr,"Scaled full sequence mismatch %d/%d\n",sequence,step);return false;}++cases;
  }
 }
 for(size_t limit:{0u,1u,7u,19u,255u})for(bool fail:{false,true})for(int choice=0;choice<3;++choice){
  Before::ScaledVector before;Port::ScaledVector port;
  before.ReSize(4);port.ReSize(4);before.SetValueAt(0,27);port.SetValueAt(0,27);
  allocation_limit=limit;inject=fail;
  const auto operation=[&](auto&v){if(choice==0)v.SetValueAt(0,SIZE_MAX);else if(choice==1)v.ReSize(128);else v.PushBack();};
  const auto run=[&](auto&v){try{operation(v);return 0;}catch(const std::bad_alloc&){return 1;}catch(const std::length_error&){return 2;}};
  events.clear();const auto a=run(before);auto expected=events;events.clear();const auto b=run(port);
  allocation_limit=SIZE_MAX;inject=false;
  if(a!=b||events!=expected||!Same(before,port))return false;
  ++cases;
 }
 static_assert(sizeof(Original::ScaledVector)==sizeof(Port::ScaledVector));
 std::printf("ScaledVector full original semantics / before-adapter fault trace passed: %zu cases\n",cases);return true;
}
}
