#include <cstdint>
#include <cmath>
#include <cstdio>
#include <limits>
#include "../../scintilla/src/Geometry.h"
extern "C" bool notex_editor_pointer_close(double,double,double,double,double,double)noexcept;
namespace NotexEnginePointerReference {
using Point=Scintilla::Internal::Point;
namespace Original{
#include "notex_reference_editor_pointer_close.inc"
}
namespace Port{
#include "notex_editor_pointer_close.inc"
}
}
extern "C" bool notex_compare_engine_pointer_reference(){using namespace NotexEnginePointerReference;uint64_t seed=0x9173fed;const auto next=[&](){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;};const double edges[]={0.,-0.,1.,-1.,0.5,-0.5,1e100,-1e100,std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()};for(unsigned i=0;i<131072;++i){double v[6];for(auto&x:v)x=i<65536?edges[next()%11]:double(int(next()%10000)-5000)/13.;Point a(v[0],v[1]),b(v[2],v[3]),t(v[4],v[5]);if(Original::Close(a,b,t)!=Port::Close(a,b,t)){std::printf("Pointer proximity mismatch %u\n",i);return false;}}std::puts("PASS pointer proximity 131072 original finite/NaN/infinite/threshold cases");return true;}
