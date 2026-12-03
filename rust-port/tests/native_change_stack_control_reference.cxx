#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <vector>
#include "scintilla_ffi_exceptions.h"
namespace Sci{using Position=ptrdiff_t;}
namespace NotexChangeStackFixture{
static bool fail_push=false;
static unsigned pushes=0;
namespace Native{
using std::exception_ptr;using std::rethrow_exception;using std::unique_ptr;using std::min;
template<class T>class vector:public std::vector<T>{
 using Base=std::vector<T>;
public:
 using Base::Base;
 void push_back(const T&v){++pushes;if(fail_push)throw std::bad_alloc();Base::push_back(v);}
};
}
#define std Native
namespace Original{
constexpr int changeModified=3,changeSaved=2;
#include "notex_change_stack_control_classes.inc"
#include "notex_reference_change_stack_control.inc"
#include "notex_reference_change_edition_control.inc"
}
namespace Port{
#include "notex_change_stack_control_classes.inc"
#include "notex_change_stack_control_methods.inc"
}
#undef std
template<class A,class B>bool SpanEqual(const A&a,const B&b){return a.start==b.start&&a.length==b.length&&a.edition==b.edition&&a.count==b.count&&static_cast<int>(a.direction)==static_cast<int>(b.direction);}
template<class A,class B>bool Same(const A&a,const B&b){if(a.steps.size()!=b.steps.size()||a.changes.size()!=b.changes.size())return false;for(size_t i=0;i<a.steps.size();++i)if(a.steps[i]!=b.steps[i])return false;for(size_t i=0;i<a.changes.size();++i)if(!SpanEqual(a.changes[i],b.changes[i]))return false;return true;}
extern "C" bool notex_compare_change_stack_control_reference(){
 size_t cases=0;uint64_t random=293;
 for(int sequence=0;sequence<128;++sequence){Original::ChangeStack a;Port::ChangeStack b;
  for(int step=0;step<1024;++step){random=random*6364136223846793005ULL+1442695040888963407ULL;const auto choice=a.steps.empty()?0:random%7;const int edition=(random>>32)%5;const int count=1+(random>>40)%8;const ptrdiff_t pos=(random>>16)%100;
   switch(choice){case 0:a.AddStep();b.AddStep();break;case 1:a.PushDeletion(pos,{edition,count});b.PushDeletion(pos,{edition,count});break;case 2:a.PushInsertion(pos,13,edition);b.PushInsertion(pos,13,edition);break;case 3:a.SetSavePoint();b.SetSavePoint();break;case 4:if(!a.changes.empty()){const auto x=a.PopSpan(count);const auto y=b.PopSpan(count);if(!SpanEqual(x,y))return false;}break;case 5:if(a.PopStep()!=b.PopStep())return false;break;default:a.Clear();b.Clear();break;}
   if(!Same(a,b))return false;
   ++cases;
  }
 }
 for(int method=0;method<3;++method){Original::ChangeStack a;Port::ChangeStack b;a.AddStep();b.AddStep();fail_push=true;unsigned ap=0,bp=0;bool ae=false,be=false;
  try{pushes=0;if(method==0)a.AddStep();else if(method==1)a.PushDeletion(7,{3,4});else a.PushInsertion(9,5,3);}catch(const std::bad_alloc&){ae=true;}ap=pushes;
  try{pushes=0;if(method==0)b.AddStep();else if(method==1)b.PushDeletion(7,{3,4});else b.PushInsertion(9,5,3);}catch(const std::bad_alloc&){be=true;}bp=pushes;fail_push=false;
  if(ae!=be||ap!=bp||!Same(a,b))return false;
  ++cases;
 }
 for(int sequence=0;sequence<128;++sequence){Original::EditionSet a;Port::EditionSet b;
  for(int step=0;step<512;++step){random=random*6364136223846793005ULL+1442695040888963407ULL;
   if(a.empty()||(random&3)){const int edition=(random>>24)%5,count=1+(random>>32)%7;Original::EditionSetPush(a,{edition,count});Port::EditionSetPush(b,{edition,count});}
   else{Original::EditionSetPop(a);Port::EditionSetPop(b);}
   if(a.size()!=b.size())return false;
   for(size_t i=0;i<a.size();++i)if(a[i].edition!=b[i].edition||a[i].count!=b[i].count)return false;
   ++cases;
  }
 }
 {Original::ChangeStack a;Port::ChangeStack b;for(int i=0;i<64;++i){a.AddStep();b.AddStep();a.PushInsertion(i,3,3);b.PushInsertion(i,3,3);a.PushDeletion(i,{3,4});b.PushDeletion(i,{3,4});a.Check();b.Check();}a.SetSavePoint();b.SetSavePoint();a.Check();b.Check();if(!Same(a,b))return false;++cases;}
 std::printf("ChangeStack/EditionSet original state and fault differential passed: %zu cases\n",cases);return true;
}
}
