#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
namespace NotexWindowsWheelFixture{
namespace Original{
#include "notex_reference_windows_wheel.inc"
}
namespace Port{
#include "notex_windows_wheel_adapter.inc"
}
extern "C" bool notex_compare_windows_wheel_reference(){size_t cases=0;for(int initial:{-1000000,-1000,-121,-120,-119,-1,0,1,119,120,121,1000,1000000})for(unsigned int high=0;high<65536;++high){const WPARAM value=(WPARAM(1)<<48)|(WPARAM(high)<<16)|0xabcd;Original::MouseWheelDelta a;Port::MouseWheelDelta b;a.wheelDelta=b.wheelDelta=initial;if(a.Accumulate(value)!=b.Accumulate(value)||a.wheelDelta!=b.wheelDelta||a.Actions()!=b.Actions()||a.wheelDelta!=b.wheelDelta)return false;++cases;}
 Original::MouseWheelDelta a;Port::MouseWheelDelta b;uint32_t random=47;for(size_t step=0;step<200000;++step){random=random*1664525+1013904223;const WPARAM value=WPARAM(random)<<16;if(a.Accumulate(value)!=b.Accumulate(value)||a.wheelDelta!=b.wheelDelta)return false;if(step%17==0&&(a.Actions()!=b.Actions()||a.wheelDelta!=b.wheelDelta))return false;++cases;}
 static_assert(sizeof(Original::MouseWheelDelta)==sizeof(Port::MouseWheelDelta));std::printf("Windows wheel remainder original differential passed: %zu cases\n",cases);return true;}
}
