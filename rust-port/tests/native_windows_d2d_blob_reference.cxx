#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d2d1_1.h>
#include <dwrite_1.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cmath>
#include <initializer_list>
#include "Geometry.h"
using namespace Scintilla::Internal;
namespace original{
#include "notex_reference_windows_d2d_blob_class.inc"
#include "notex_reference_windows_d2d_blob.inc"
}
namespace port{
#include "notex_windows_d2d_blob_ffi.inc"
#include "notex_reference_windows_d2d_blob_class.inc"
#include "notex_windows_d2d_blob_methods.inc"
}
extern "C" int notex_compare_windows_d2d_blob_reference(){
 size_t count=0;const IID unknown{0xabcdef01,2,3,{4,5,6,7,8,9,10,11}};
 for(double width:{-1.0e30,-12.75,-0.0,0.0,1.0,13.75,1.0e30}){
  original::BlobInline a(width);port::BlobInline b(width);IDWriteInlineObject*oa=&a,*ob=&b;
  for(const IID&iid:{IID_IUnknown,__uuidof(IDWriteInlineObject),unknown})for(bool present:{false,true}){void*pa=reinterpret_cast<void*>(123),*pb=pa;const auto ha=oa->QueryInterface(iid,present?&pa:nullptr),hb=ob->QueryInterface(iid,present?&pb:nullptr);if(ha!=hb||(pa==oa)!=(pb==ob)||(pa==nullptr)!=(pb==nullptr))return 1;count++;}
  for(bool present:{false,true}){DWRITE_INLINE_OBJECT_METRICS ma{},mb{};if(oa->GetMetrics(present?&ma:nullptr)!=ob->GetMetrics(present?&mb:nullptr)||std::memcmp(&ma,&mb,sizeof(ma)))return 2;DWRITE_OVERHANG_METRICS ha{1,2,3,4},hb=ha;if(oa->GetOverhangMetrics(present?&ha:nullptr)!=ob->GetOverhangMetrics(present?&hb:nullptr)||std::memcmp(&ha,&hb,sizeof(ha)))return 3;}
  for(unsigned mask=0;mask<4;mask++){DWRITE_BREAK_CONDITION aa=DWRITE_BREAK_CONDITION_CAN_BREAK,ab=aa,ba=aa,bb=aa;const auto ha=oa->GetBreakConditions(mask&1?&aa:nullptr,mask&2?&ab:nullptr),hb=ob->GetBreakConditions(mask&1?&ba:nullptr,mask&2?&bb:nullptr);if(ha!=hb||aa!=ba||ab!=bb)return 4;}
  if(oa->AddRef()!=ob->AddRef()||oa->Release()!=ob->Release()||oa->Draw(nullptr,nullptr,0,0,false,false,nullptr)!=ob->Draw(nullptr,nullptr,0,0,false,false,nullptr))return 5;
 }
 std::printf("DirectWrite inline COM original/Rust: %zu IID/metrics/null-response cases passed\n",count);return 0;
}
