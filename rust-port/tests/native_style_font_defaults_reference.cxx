#include <climits>
#include <cstdio>
#include <stdexcept>
#include <vector>
namespace NotexStyleFontDefaultsFixture {
static std::vector<int> trace;
static int result;
static bool throwing;
struct Fault {~Fault(){trace.push_back(3);}};
int PlatformFontSize(){trace.push_back(1);if(throwing)throw Fault();trace.push_back(2);return result;}
#define NOTEX_STYLE_FONT_TYPES \
constexpr int FontSizeMultiplier=100; \
struct FontSpecification{const char*fontName;int size;static constexpr int sensibleFontSize=10;FontSpecification(const char*n,int s):fontName(n),size(s){trace.push_back(4);}}; \
struct Style:FontSpecification{explicit Style(const char*)noexcept;}; \
namespace Platform{int DefaultFontSize(){return PlatformFontSize();}}
namespace Original {NOTEX_STYLE_FONT_TYPES
#include "notex_reference_style_font_defaults.inc"
}
namespace Port {NOTEX_STYLE_FONT_TYPES
#include "notex_style_font_defaults_adapter.inc"
}
#undef NOTEX_STYLE_FONT_TYPES
extern "C" bool notex_compare_style_font_defaults_reference(){
 size_t cases=0;const char*name="font";
 for(int value=-10000;value<10000;++value)for(bool fail:{false,true}){
  result=value;throwing=fail;trace.clear();Original::Style a(name);auto expected=trace;trace.clear();Port::Style b(name);
  if(a.size!=b.size||a.fontName!=b.fontName||trace!=expected)return false;
  ++cases;
 }
 std::printf("Style platform font fallback/scaling original differential passed: %zu cases\n",cases);return true;
}
}
