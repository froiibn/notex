#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <limits>
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
using namespace Scintilla;
#ifndef MK_ALT
#define MK_ALT 0x20
#endif
namespace {
using XYPOSITION=double;
struct Point{double x,y;Point operator-(Point b)const noexcept{return {x-b.x,y-b.y};}};
struct PRectangle{double width;double Width()const noexcept{return width;}};
struct HorizontalScrollRange {int pageWidth,documentWidth;};
enum class DragDrop {none,dragging};
std::vector<std::pair<int,unsigned int>> metrics;int horizontal=4,vertical=4;
int SystemMetricsForDpi(int code,unsigned int dpi){metrics.emplace_back(code,dpi);return code==SM_CXDRAG?horizontal:vertical;}
constexpr sptr_t extendedKeyboard=1<<24;
struct Base {unsigned int dpi=96;DragDrop inDragDrop=DragDrop::none;int scrollWidth=0,last=-123;double width=0;bool horizontalScrollBarVisible=true,wrap=false;PRectangle GetTextRectangle()const noexcept{return {width};}bool Wrapping()const noexcept{return wrap;}void HorizontalScrollTo(int p){last=p;}};
#define DECLARE_WINDOW struct ScintillaWin:Base {bool DragThreshold(Point,Point);DWORD EffectFromState(DWORD)const noexcept;HorizontalScrollRange GetHorizontalScrollRange()const;void HorizontalScrollToClamped(int);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_policy.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_policy_adapter.inc"
}
}
extern "C" bool notex_compare_windows_policy_reference(){size_t cases=0;
	for(uptr_t key=0;key<65536;++key){if(Original::KeyTranslate(key)!=Port::KeyTranslate(key))return false;for(sptr_t bits:{sptr_t(0),sptr_t(1),extendedKeyboard,extendedKeyboard|1,sptr_t(-1),sptr_t(1)<<40}){if(Original::KeyboardIsNumericKeypadFunction(key,bits)!=Port::KeyboardIsNumericKeypadFunction(key,bits))return false;++cases;}}
	for(uptr_t key:{uptr_t(0xffffffff),uptr_t(0x100000000),std::numeric_limits<uptr_t>::max()})if(Original::KeyTranslate(key)!=Port::KeyTranslate(key))return false;
	Original::ScintillaWin a;Port::ScintillaWin b;for(bool dragging:{false,true})for(DWORD keys=0;keys<1024;++keys){a.inDragDrop=b.inDragDrop=dragging?DragDrop::dragging:DragDrop::none;if(a.EffectFromState(keys)!=b.EffectFromState(keys))return false;++cases;}
	for(double width:{-10.5,0.0,1.9,5.5,20.0,100.0,500.0})for(int scroll:{-10,0,1,4,20,99,100,500,2000000000})for(int flags=0;flags<4;++flags){a.width=b.width=width;a.scrollWidth=b.scrollWidth=scroll;a.wrap=b.wrap=flags&1;a.horizontalScrollBarVisible=b.horizontalScrollBarVisible=flags&2;const auto x=a.GetHorizontalScrollRange(),y=b.GetHorizontalScrollRange();if(x.pageWidth!=y.pageWidth||x.documentWidth!=y.documentWidth)return false;for(int position:{-500,0,1,9,500,2000000000}){a.HorizontalScrollToClamped(position);b.HorizontalScrollToClamped(position);if(a.last!=b.last)return false;++cases;}}
	for(double dx:{-100.9,-5.0,-4.9,-4.0,-0.0,0.1,3.9,4.0,4.9,5.0,100.0,std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()})for(double dy:{-8.5,0.0,3.9,4.0,5.0})for(int x:{0,4,8})for(int y:{0,4,8}){horizontal=x;vertical=y;metrics.clear();const bool first=a.DragThreshold({10,12},{10-dx,12-dy});const auto reads=metrics;metrics.clear();const bool second=b.DragThreshold({10,12},{10-dx,12-dy});if(first!=second||reads!=metrics)return false;++cases;}
	std::printf("Windows keyboard/drag/range original differential passed: %zu cases\n",cases);return true;
}
