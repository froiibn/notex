#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
namespace PortDefaults {
#include "view_defaults_fixture.inc"
#include "../engine/scintilla_view_defaults_native.inc"
#include "../engine/scintilla_view_defaults_methods.inc"
using Scintilla::Internal::ColourRGBA;using ColourOptional=std::optional<ColourRGBA>;
#include "notex_optional_colour_adapter.inc"
}
namespace OriginalDefaults {
#include "view_defaults_fixture.inc"
#include "notex_reference_view_defaults.inc"
using Scintilla::Internal::ColourRGBA;using ColourOptional=std::optional<ColourRGBA>;
#include "notex_reference_optional_colour.inc"
}
extern "C" bool notex_compare_view_defaults_reference(){
 PortDefaults::PrintParameters a;OriginalDefaults::PrintParameters b;
 if(a.magnification!=b.magnification||a.colourMode!=b.colourMode||a.wrapState!=b.wrapState)return false;
 for(int failure=0;failure<=2;++failure){PortDefaults::events.clear();OriginalDefaults::events.clear();PortDefaults::fail=OriginalDefaults::fail=failure;bool at=false,bt=false;
  try{PortDefaults::EditView x;if(x.tabWidthMinimumPixels!=2||!x.drawOverstrikeCaret||!x.bufferedDraw||x.phasesDraw!=Scintilla::PhasesDraw::Two||x.lineWidthMaxSeen!=0||!x.additionalCaretsBlink||!x.additionalCaretsVisible||x.imeCaretBlockOverride||x.maxLayoutThreads!=1||x.tabArrowHeight!=4||x.customDrawTabArrow||x.customDrawWrapMarker)return false;}catch(const std::runtime_error&){at=true;}
  try{OriginalDefaults::EditView x;if(x.tabWidthMinimumPixels!=2||!x.drawOverstrikeCaret||!x.bufferedDraw||x.phasesDraw!=Scintilla::PhasesDraw::Two||x.lineWidthMaxSeen!=0||!x.additionalCaretsBlink||!x.additionalCaretsVisible||x.imeCaretBlockOverride||x.maxLayoutThreads!=1||x.tabArrowHeight!=4||x.customDrawTabArrow||x.customDrawWrapMarker)return false;}catch(const std::runtime_error&){bt=true;}
  if(at!=bt||PortDefaults::events.size()!=OriginalDefaults::events.size())return false;
  for(size_t i=0;i<PortDefaults::events.size();++i)if(PortDefaults::events[i].operation!=OriginalDefaults::events[i].operation||PortDefaults::events[i].value!=OriginalDefaults::events[i].value)return false;
 }
 for(size_t enabled:{size_t(0),size_t(1),size_t(2),size_t(-1),size_t(1)<<63})for(unsigned high:{0u,0x80u,0xffu})for(unsigned rgb=0;rgb<0x1000000;rgb+=127){
  const intptr_t value=static_cast<intptr_t>((static_cast<uint64_t>(high)<<56)|rgb|(static_cast<uint64_t>(high)<<24));
  const auto x=PortDefaults::OptionalColour(enabled,value),y=OriginalDefaults::OptionalColour(enabled,value);
  if(x.has_value()!=y.has_value()||(x&&x->AsInteger()!=y->AsInteger()))return false;
 }
 std::puts("PASS original view/print constructor policies, cache failure lifetime, OptionalColour enabled/high-bit RGB");return true;
}
