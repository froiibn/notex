#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortHeader {
using namespace Scintilla;using namespace Scintilla::Internal;
enum class WorkItems{none=0,style=1,updateUI=2};
enum class XYScrollOptions{none=0,useMargin=1,vertical=2,horizontal=4,all=7};
#include "../engine/editor_policy_header_ffi.inc"
#include "notex_work_needed_adapter.inc"
#include "notex_wrap_pending_adapter.inc"
#include "notex_scroll_or_adapter.inc"
struct Editor{
 struct Style{int margin=0;int ExternalMarginWidth()const noexcept{return margin;}}vs;
 int redraws=0;bool fail=false;void InvalidateStyleRedraw(){++redraws;if(fail)throw std::runtime_error("redraw");}
 template<typename T>
#include "../engine/editor_set_appearance.inc"
#include "notex_point_parameters_adapter.inc"
#include "notex_optional_fold_adapter.inc"
 struct XYScrollPosition{int xOffset;Sci::Line topLine;
#include "notex_scroll_equal_adapter.inc"
 };
};
static_assert(Editor::OptionalFoldLevel(-1)==std::nullopt);
static_assert(Editor::OptionalFoldLevel(7)==static_cast<FoldLevel>(7));
static_assert((XYScrollOptions::vertical|XYScrollOptions::horizontal)==static_cast<XYScrollOptions>(6));
}
namespace OriginalHeader {
using namespace Scintilla;using namespace Scintilla::Internal;
enum class WorkItems{none=0,style=1,updateUI=2};
enum class XYScrollOptions{none=0,useMargin=1,vertical=2,horizontal=4,all=7};
#include "notex_reference_work_needed.inc"
#include "notex_reference_wrap_pending.inc"
#include "notex_reference_scroll_or.inc"
struct Editor{
 struct Style{int margin=0;int ExternalMarginWidth()const noexcept{return margin;}}vs;
 int redraws=0;bool fail=false;void InvalidateStyleRedraw(){++redraws;if(fail)throw std::runtime_error("redraw");}
 template<typename T>
#include "notex_reference_set_appearance.inc"
#include "notex_reference_point_parameters.inc"
#include "notex_reference_optional_fold.inc"
 struct XYScrollPosition{int xOffset;Sci::Line topLine;
#include "notex_reference_scroll_equal.inc"
 };
};
}
namespace{
bool WorkAndWrap(){
 PortHeader::WorkNeeded a;OriginalHeader::WorkNeeded b;if(static_cast<int>(a.items)!=static_cast<int>(b.items)||a.upTo!=b.upTo)return false;
 PortHeader::WrapPending c;OriginalHeader::WrapPending d;if(c.start!=d.start||c.end!=d.end)return false;
 uint64_t seed=12345;for(int iteration=0;iteration<100000;++iteration){seed=seed*6364136223846793005ULL+1;const int op=(seed>>32)%7,first=static_cast<int>((seed>>12)%2000)-500,last=static_cast<int>((seed>>4)%2500)-300;
  if(op==0){a.Reset();b.Reset();c.Reset();d.Reset();}else{const int flags=(seed>>47)&255;a.Need(static_cast<PortHeader::WorkItems>(flags),first);b.Need(static_cast<OriginalHeader::WorkItems>(flags),first);if(op<4){if(c.AddRange(first,last)!=d.AddRange(first,last))return false;}else if(op<6){c.Wrapped(first);d.Wrapped(first);}else{c.Wrapped(c.start);d.Wrapped(d.start);}}
  if(static_cast<int>(a.items)!=static_cast<int>(b.items)||a.upTo!=b.upTo||c.start!=d.start||c.end!=d.end||c.NeedsWrap()!=d.NeedsWrap())return false;
 }return true;
}
struct Proxy{bool equal;std::vector<int>*events;bool operator!(){events->push_back(1);return !equal;}};
struct Appearance{
 Appearance(const Appearance&)=default;
 int value=0;std::vector<int>*events=nullptr;int fail=-1;
 Proxy operator==(Appearance&other){events->push_back(0);if(fail==0)throw std::runtime_error("equal");return{value==other.value,events};}
 Appearance&operator=(Appearance&other){events->push_back(2);if(fail==2)throw std::runtime_error("assign");value=other.value;return*this;}
};
bool GenericAppearance(){for(int first:{0,1})for(int last:{0,1})for(int failure:{-1,0,2,3}){PortHeader::Editor a;OriginalHeader::Editor b;std::vector<int>x,y;Appearance ax{first,&x,failure},ay{last,&x,failure},bx{first,&y,failure},by{last,&y,failure};a.fail=b.fail=failure==3;bool at=false,bt=false,ar=false,br=false;try{ar=a.SetAppearance(ax,ay);}catch(const std::runtime_error&){at=true;}try{br=b.SetAppearance(bx,by);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&ar!=br)||ax.value!=bx.value||a.redraws!=b.redraws||x!=y)return false;}return true;}
bool Geometry(){PortHeader::Editor a;OriginalHeader::Editor b;for(int margin:{-100,0,25,0x7fffffff})for(uintptr_t x:{uintptr_t(0),uintptr_t(1),uintptr_t(1)<<53,uintptr_t(-1)})for(intptr_t y:{INTPTR_MIN,intptr_t(-1),intptr_t(0),INTPTR_MAX}){a.vs.margin=b.vs.margin=margin;const auto p=a.PointFromParameters(x,y),q=b.PointFromParameters(x,y);if(p!=q)return false;const volatile intptr_t value=y;const auto first=a.OptionalFoldLevel(value),last=b.OptionalFoldLevel(value);if(first!=last)return false;}
 for(int x=-5;x<=5;++x)for(int y=-5;y<=5;++y)for(ptrdiff_t top:{PTRDIFF_MIN,ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(100),PTRDIFF_MAX}){PortHeader::Editor::XYScrollPosition p{x,top},q{y,top};OriginalHeader::Editor::XYScrollPosition r{x,top},s{y,top};if((p==q)!=(r==s))return false;}
 for(int x=0;x<256;++x)for(int y=0;y<256;++y){const volatile int left=x,right=y;const auto p=static_cast<PortHeader::XYScrollOptions>(left)|static_cast<PortHeader::XYScrollOptions>(right);const auto q=static_cast<OriginalHeader::XYScrollOptions>(left)|static_cast<OriginalHeader::XYScrollOptions>(right);if(static_cast<int>(p)!=static_cast<int>(q))return false;}
 return true;
}
}
extern "C" bool notex_compare_editor_policy_header_reference(){if(!WorkAndWrap()||!GenericAppearance()||!Geometry())return false;std::puts("PASS original Editor header wrapping/work queues, generic appearance proxy operators/failures, point/fold/scroll runtime and C++17 constexpr");return true;}

