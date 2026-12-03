#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <limits>
#include <tuple>
namespace Sci {using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
namespace {
namespace Original {
#include "notex_reference_cell_width_type.inc"
#include "notex_reference_cell_view_types.inc"
}
namespace Port {
#include "notex_cell_width_type_adapter.inc"
#include "notex_cell_view_types_adapter.inc"
}
}
extern "C" bool notex_compare_cell_types_reference(){size_t cases=0;
	static_assert(sizeof(Original::CountWidths)==sizeof(Port::CountWidths));static_assert(sizeof(Original::SplitView)==sizeof(Port::SplitView));static_assert(sizeof(Original::ChangedRange)==sizeof(Port::ChangedRange));
	for(Sci::Position base=-15;base<16;++base)for(Sci::Position other=-15;other<16;++other){Original::CountWidths a(base,other);Port::CountWidths b(base,other);for(int length=-2;length<8;++length){a.CountChar(length);b.CountChar(length);const auto x=-a;const auto y=-b;if(a.WidthUTF32()!=b.WidthUTF32()||a.WidthUTF16()!=b.WidthUTF16()||a.countBasePlane!=b.countBasePlane||a.countOtherPlanes!=b.countOtherPlanes||x.countBasePlane!=y.countBasePlane||x.countOtherPlanes!=y.countOtherPlanes)return false;++cases;}}
	for(Sci::Position start=-3;start<13;++start)for(Sci::Position end=-3;end<13;++end)for(Sci::Position next=-3;next<13;++next)for(Sci::Position last=-3;last<13;++last){Original::ChangedRange a(start,end),x(next,last);Port::ChangedRange b(start,end),y(next,last);if(a.Empty()!=b.Empty())return false;a.Merge(x);b.Merge(y);if(a.start!=b.start||a.end!=b.end)return false;a.Merge(a);b.Merge(b);if(a.start!=b.start||a.end!=b.end)return false;++cases;}
	std::array<char,512> left{},right{};for(size_t i=0;i<left.size();++i){left[i]=static_cast<char>(i*31);right[i]=static_cast<char>(i*17);}
	for(size_t first=0;first<=32;++first)for(size_t second=0;second<=32;++second)for(size_t gap=0;gap<=8;++gap){Original::SplitView a{left.data()+16,first,right.data()+64+gap-first,first+second};Port::SplitView b{a.segment1,a.length1,a.segment2,a.length};for(size_t position=0;position<=first+second+3;++position){if(a.CharAt(position)!=b.CharAt(position))return false;++cases;}
	 for(int fields=0;fields<16;++fields){Original::SplitView x{a.segment1+(fields&1?1:0),a.length1+(fields&2?1:0),a.segment2+(fields&4?1:0),a.length+(fields&8?1:0)};Port::SplitView y{x.segment1,x.length1,x.segment2,x.length};if((a==x)!=(b==y)||(a!=x)!=(b!=y))return false;++cases;}
	}
	Original::SplitView a;Port::SplitView b;if(a.CharAt(0)!=b.CharAt(0)||a.CharAt(std::numeric_limits<size_t>::max())!=b.CharAt(std::numeric_limits<size_t>::max()))return false;
	std::printf("CellBuffer support types original differential passed: %zu cases\n",cases);return true;
}
