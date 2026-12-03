#define NOMINMAX
#include <windows.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <tuple>
#include <vector>
namespace NotexWindowsBoundsFixtureState{std::vector<std::tuple<int,LONG,LONG,LONG,LONG>> events;int flags=0,combination=1;}
HRGN NotexWindowsBoundsCreateIndirect(const RECT *r){using namespace NotexWindowsBoundsFixtureState;events.emplace_back(0,r->left,r->top,r->right,r->bottom);return flags&1?reinterpret_cast<HRGN>(1):nullptr;}
HRGN NotexWindowsBoundsCreate(int a,int b,int c,int d){using namespace NotexWindowsBoundsFixtureState;events.emplace_back(1,a,b,c,d);return flags&2?reinterpret_cast<HRGN>(2):nullptr;}
int NotexWindowsBoundsCombine(HRGN a,HRGN b,HRGN c,int mode){using namespace NotexWindowsBoundsFixtureState;events.emplace_back(2,LONG(reinterpret_cast<uintptr_t>(a)),LONG(reinterpret_cast<uintptr_t>(b)),LONG(reinterpret_cast<uintptr_t>(c)),mode);return combination;}
void NotexWindowsBoundsDelete(HRGN p){NotexWindowsBoundsFixtureState::events.emplace_back(3,LONG(reinterpret_cast<uintptr_t>(p)),0,0,0);}
#define CreateRectRgnIndirect NotexWindowsBoundsCreateIndirect
#define CreateRectRgn NotexWindowsBoundsCreate
#define CombineRgn NotexWindowsBoundsCombine
#define DeleteRgn NotexWindowsBoundsDelete
namespace NotexWindowsBoundsFixture{
struct PRectangle{double left,top,right,bottom;bool Empty()const{return right<=left||bottom<=top;}bool Contains(PRectangle r)const{return r.left>=left&&r.top>=top&&r.right<=right&&r.bottom<=bottom;}};
RECT RectFromPRectangle(PRectangle r){return {LONG(r.left),LONG(r.top),LONG(r.right),LONG(r.bottom)};}
namespace Original{
#include "notex_reference_windows_bounds.inc"
}
namespace Port{
#include "notex_windows_bounds_adapter.inc"
}
extern "C" bool notex_compare_windows_bounds_reference(){using namespace NotexWindowsBoundsFixtureState;size_t cases=0;
 for(double left:{-10.7,0.0,3.9,10.1})for(double top:{-10.7,0.0,3.9,10.1})for(double right:{-10.7,0.0,3.9,10.1})for(double bottom:{-10.7,0.0,3.9,10.1})for(int mask=0;mask<8;++mask)for(int result:{ERROR,NULLREGION,SIMPLEREGION,COMPLEXREGION,17}){flags=mask;combination=result;PRectangle bounds{0,0,10,10},check{left,top,right,bottom};auto region=reinterpret_cast<HRGN>(size_t(mask&4?7:0));events.clear();const bool a=Original::BoundsContains(bounds,region,check);const auto trace=events;events.clear();const bool b=Port::BoundsContains(bounds,region,check);if(a!=b||trace!=events)return false;++cases;}
 std::printf("Windows update-region bounds original differential passed: %zu cases\n",cases);return true;}
}
