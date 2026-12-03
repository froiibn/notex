#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "Geometry.h"
#include "Debugging.h"
namespace original{
#include "windows_d2d_clusters_fixture.inc"
#include "notex_reference_windows_d2d_clusters.inc"
}
namespace port{
#include "windows_d2d_clusters_fixture.inc"
struct NotexD2DTextValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;Scintilla::Internal::PRectangle rect{};};
extern "C" int notex_windows_d2d_clusters(void*,bool(*)(void*,unsigned,NotexD2DTextValue*)noexcept)noexcept;
HRESULT MeasurePositions(TextPositions&poses,const TextWide&tbuf,IDWriteTextFormat*pTextFormat){
#include "notex_windows_d2d_clusters_body.inc"
}
}
extern "C" int notex_compare_windows_d2d_clusters_reference(){
 size_t count=0;
 for(unsigned length=0;length<=64;length++)for(unsigned seed=0;seed<32;seed++)for(int failure=0;failure<6;failure++)for(bool font:{false,true}){
  std::vector<double>a(length+2,-12345.125),b=a;std::vector<wchar_t>chars(length,L'x');original::TextWide wa{chars.data(),int(length)};port::TextWide wb{chars.data(),int(length)};original::TextPositions pa{a.data()};port::TextPositions pb{b.data()};original::IDWriteTextFormat fa;port::IDWriteTextFormat fb;
  original::ClusterTrace::metrics.clear();port::ClusterTrace::metrics.clear();unsigned left=length;while(left){const unsigned segment=std::min(left,1+(seed+left)%4);const float width=float(int(seed%9)-3)*0.375f+float(left)/7.0f;original::ClusterTrace::metrics.push_back({width,static_cast<unsigned short>(segment)});port::ClusterTrace::metrics.push_back({width,static_cast<unsigned short>(segment)});left-=segment;}
  original::ClusterTrace::events.clear();port::ClusterTrace::events.clear();original::ClusterTrace::failure=port::ClusterTrace::failure=failure;
  int ta=0,tb=0;HRESULT ha=0,hb=0;try{ha=original::MeasurePositions(pa,wa,font?&fa:nullptr);}catch(const std::bad_alloc&){ta=1;}catch(const std::runtime_error&){ta=2;}
  try{hb=port::MeasurePositions(pb,wb,font?&fb:nullptr);}catch(const std::bad_alloc&){tb=1;}catch(const std::runtime_error&){tb=2;}
  if(ta!=tb||ha!=hb||a!=b||original::ClusterTrace::events!=port::ClusterTrace::events){std::fprintf(stderr,"D2D clusters length%u seed%u fail%d font%d exception%d/%d hr%lx/%lx\n",length,seed,failure,font,ta,tb,ha,hb);return 1;}count++;
 }
 std::printf("DirectWrite cluster original/Rust: %zu interpolation/failure/unwind cases passed\n",count);return 0;
}
