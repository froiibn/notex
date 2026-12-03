#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <limits>
#include <vector>
namespace Sci {using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
#define PLATFORM_ASSERT(value) ((void)0)
namespace {
namespace Original {
#include "notex_reference_document_ranges.inc"
}
namespace Port {
#include "notex_document_ranges_adapter.inc"
}
}
extern "C" bool notex_compare_document_ranges_reference(){
	static_assert(sizeof(Original::Range)==sizeof(Port::Range)&&alignof(Original::Range)==alignof(Port::Range));static_assert(sizeof(Original::ForwardRange)==sizeof(Port::ForwardRange));
	std::vector<Sci::Position> positions;for(Sci::Position p=-6;p<=8;++p)positions.push_back(p);positions.push_back(std::numeric_limits<Sci::Position>::min());positions.push_back(std::numeric_limits<Sci::Position>::max());positions.push_back(Sci::Position(1)<<40);
	size_t cases=0;for(auto start:positions)for(auto end:positions){Original::Range a(start,end);Port::Range b(start,end);if(a.First()!=b.First()||a.Last()!=b.Last()||a.Empty()!=b.Empty()||a.Valid()!=b.Valid())return false;
	 for(auto first:positions){if(a.Contains(first)!=b.Contains(first)||a.ContainsCharacter(first)!=b.ContainsCharacter(first))return false;if(start<=end){Original::ForwardRange x(start,end);Port::ForwardRange y(start,end);if(x.ContainsCharacter(first)!=y.ContainsCharacter(first))return false;}
	  for(auto last:positions){Original::Range x(first,last);Port::Range y(first,last);if(a.Contains(x)!=b.Contains(y)||a.Overlaps(x)!=b.Overlaps(y)){std::fprintf(stderr,"directional range mismatch\n");return false;}++cases;}
	 }
	}
	std::printf("Document directional range original differential passed: %zu range pairs\n",cases);return true;
}
