#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <string>
#include <string_view>
#include "notex_small_state_header_abi.h"
namespace NotexSmallStateHeaderFixture{
enum class RepresentationAppearance{Blob};
struct ColourRGBA{unsigned value=0;};
namespace Original{
#include "notex_reference_small_position_classes.inc"
#include "notex_reference_small_edition_class.inc"
}
namespace Port{
#include "notex_small_position_classes.inc"
#include "notex_small_edition_class.inc"
}
extern "C" bool notex_compare_small_state_headers_reference(){
 constexpr Port::EditionCount a{1,2},b{1,2},c{2,2};static_assert(a==b&&!(a==c));
 Original::SpecialRepresentations original;Port::SpecialRepresentations port;
 size_t cases=0;
 for(unsigned ch=0;ch<256;++ch)for(unsigned value=0;value<65536;++value){original.startByteHasReprs[ch]=port.startByteHasReprs[ch]=static_cast<unsigned short>(value);if(original.MayContain(ch)!=port.MayContain(ch))return false;++cases;}
 for(int start:{INT_MIN,-10000,-1,0,1,10000,INT_MAX})for(int length:{INT_MIN,-10000,-1,0,1,10000,INT_MAX}){
  const auto sum=static_cast<long long>(start)+length;if(sum<INT_MIN||sum>INT_MAX)continue;
  Original::TextSegment x(start,length);Port::TextSegment y(start,length);if(x.end()!=y.end())return false;++cases;
 }
 uint64_t random=97;for(unsigned i=0;i<100000;++i){random=random*6364136223846793005ULL+1442695040888963407ULL;const int edition=static_cast<int>(random);const int count=static_cast<int>(random>>32);for(int bit=0;bit<4;++bit){Original::EditionCount a{edition,count},b{edition^(bit&1),count^((bit>>1)&1)};Port::EditionCount c{a.edition,a.count},d{b.edition,b.count};if((a==b)!=(c==d))return false;}++cases;}
 static_assert(sizeof(Original::SpecialRepresentations)==sizeof(Port::SpecialRepresentations)&&sizeof(Original::TextSegment)==sizeof(Port::TextSegment)&&sizeof(Original::EditionCount)==sizeof(Port::EditionCount));
 std::printf("Small state header original differential passed: %zu cases\n",cases);return true;
}
}
