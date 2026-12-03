#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include "ScintillaTypes.h"
#include "Geometry.h"
namespace PortIndicatorHeader{
using namespace Scintilla;using namespace Scintilla::Internal;class Surface;
#include "notex_indicator_header_adapter.inc"
#include "notex_indicator_header_setters_adapter.inc"
}
namespace OriginalIndicatorHeader{
using namespace Scintilla;using namespace Scintilla::Internal;class Surface;
#include "notex_reference_indicator_header.inc"
#include "notex_reference_indicator_header_setters.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){return a.sacNormal.style==b.sacNormal.style&&a.sacNormal.fore==b.sacNormal.fore&&a.sacHover.style==b.sacHover.style&&a.sacHover.fore==b.sacHover.fore&&a.under==b.under&&a.fillAlpha==b.fillAlpha&&a.outlineAlpha==b.outlineAlpha&&a.attributes==b.attributes&&a.strokeWidth==b.strokeWidth&&a.IsDynamic()==b.IsDynamic()&&a.OverridesTextFore()==b.OverridesTextFore()&&a.Flags()==b.Flags();}
}
extern "C" bool notex_compare_indicator_header_reference(){
 static_assert(sizeof(PortIndicatorHeader::StyleAndColour)==sizeof(OriginalIndicatorHeader::StyleAndColour));
 static_assert(sizeof(PortIndicatorHeader::Indicator)==sizeof(OriginalIndicatorHeader::Indicator));
 static_assert(offsetof(PortIndicatorHeader::Indicator,strokeWidth)==offsetof(OriginalIndicatorHeader::Indicator,strokeWidth));
 PortIndicatorHeader::Indicator initial;OriginalIndicatorHeader::Indicator original;if(!Same(initial,original))return false;
 for(int first=-1;first<64;++first)for(int second=-1;second<64;++second)for(unsigned colour:{0u,1u,0x123456u,0x80abcdefu,0xff000000u,0xffffffffu})for(unsigned other:{0u,0x123456u,0xff000000u,0xffffffffu}){
  const auto normal=static_cast<Scintilla::IndicatorStyle>(first),hover=static_cast<Scintilla::IndicatorStyle>(second);
  PortIndicatorHeader::Indicator a(normal,Scintilla::Internal::ColourRGBA(static_cast<int>(colour)),true,-20,270);OriginalIndicatorHeader::Indicator b(normal,Scintilla::Internal::ColourRGBA(static_cast<int>(colour)),true,-20,270);
  a.sacHover.style=b.sacHover.style=hover;a.sacHover.fore=b.sacHover.fore=Scintilla::Internal::ColourRGBA(static_cast<int>(other));
  const bool equalA=a.sacNormal==a.sacHover,equalB=b.sacNormal==b.sacHover;
  if(equalA!=equalB||!Same(a,b)||a.SetStyle(hover)!=b.SetStyle(hover)||!Same(a,b)||a.SetFore(Scintilla::Internal::ColourRGBA(static_cast<int>(other)))!=b.SetFore(Scintilla::Internal::ColourRGBA(static_cast<int>(other)))||!Same(a,b))return false;
 }
 std::puts("PASS original Indicator header ABI/defaults/equality/dynamic/text-fore predicates and SetStyle/SetFore state policy");return true;
}
