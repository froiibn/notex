#include <algorithm>
#include <array>
#include <atomic>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <future>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
namespace PortMeasure{
#include "edit_view_measure_fixture.inc"
#include "../engine/scintilla_edit_view_measure_native.inc"
#include "../engine/scintilla_edit_view_measure_methods.inc"
}
namespace OriginalMeasure{
#include "edit_view_measure_fixture.inc"
#include "notex_reference_edit_view_measure.inc"
}
namespace{
template<typename Scene>void Set(Scene&s,int style,int representation,int count,int control,int tab){s.style.controlCharWidth=control;s.style.tabDrawMode=static_cast<Scintilla::TabDrawMode>(tab);s.style.styles[1].visible=style==0;if(style==2)std::strcpy(s.style.styles[1].invisibleRepresentation,"hide");for(int index=0;index<400;++index){s.line.chars[index]=static_cast<char>('a'+index%20);s.line.styles[index]=1;}s.line.chars[0]=count==1?' ': '\t';s.line.numCharsInLine=38;s.representation.appearance=representation==2?Scintilla::RepresentationAppearance::Plain:Scintilla::RepresentationAppearance::Blob;s.segments.emplace_back(0,count,representation?&s.representation:nullptr);s.segments.emplace_back(count,300,nullptr);}
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()||!std::equal(a.trace.events.begin(),a.trace.events.end(),b.trace.events.begin(),[](const auto &x,const auto &y){return x.op==y.op&&x.first==y.first&&x.second==y.second&&x.real==y.real&&x.text==y.text;})){std::fprintf(stderr,"measurement accessor order mismatch %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}if(a.line.widths!=b.line.widths||a.next!=b.next)return false;if(static_cast<bool>(a.line.bidiData)!=static_cast<bool>(b.line.bidiData))return false;if(a.line.bidiData){if(a.line.bidiData->widthReprs!=b.line.bidiData->widthReprs)return false;for(size_t i=0;i<a.line.bidiData->stylesFonts.size();++i){const auto &x=a.line.bidiData->stylesFonts[i];const auto &y=b.line.bidiData->stylesFonts[i];if(static_cast<bool>(x)!=static_cast<bool>(y)||(x&&x->value!=y->value))return false;}}return true;}
bool Segments(){for(int style=0;style<3;++style)for(int repr=0;repr<3;++repr)for(int count:{1,2,5,200})for(int control:{-1,0,8})for(int tab:{0,1,2,3})for(int flags=0;flags<4;++flags){PortMeasure::Scene a;OriginalMeasure::Scene b;Set(a,style,repr,count,control,tab);Set(b,style,repr,count,control,tab);PortMeasure::LayoutSegments(&a.cache,&a.surface,a.style,&a.line,a.segments,a.next,flags&1,flags&2);OriginalMeasure::LayoutSegments(&b.cache,&b.surface,b.style,&b.line,b.segments,b.next,flags&1,flags&2);if(!Same(a,b)){std::fprintf(stderr,"segment case %d/%d/%d/%d/%d/%d\n",style,repr,count,control,tab,flags);return false;}}return true;}
bool Bidi(){for(bool enabled:{false,true})for(bool existing:{false,true})for(int length:{-1,0,1,3,20,37})for(int tab:{0,1,2,3}){PortMeasure::Scene a;OriginalMeasure::Scene b;Set(a,0,0,3,0,tab);Set(b,0,0,3,0,tab);a.model.bidi=b.model.bidi=enabled;a.line.numCharsInLine=b.line.numCharsInLine=length;for(int index=2;index<length;index+=4){a.line.chars[index]=b.line.chars[index]=static_cast<char>(0xe2);a.line.chars[index+1]=b.line.chars[index+1]=static_cast<char>(0x82);a.line.chars[index+2]=b.line.chars[index+2]=static_cast<char>(0xac);}if(existing){a.line.bidiData=std::make_unique<PortMeasure::BidiData>();b.line.bidiData=std::make_unique<OriginalMeasure::BidiData>();}a.view.UpdateBidiData(a.model,a.style,&a.line);b.view.UpdateBidiData(b.model,b.style,&b.line);if(!Same(a,b))return false;}return true;}
bool ConcurrentWorkers(){
 for(int count:{2,4,8}){
  PortMeasure::Scene a;OriginalMeasure::Scene b;Set(a,0,0,3,0,0);Set(b,0,0,3,0,0);a.segments.clear();b.segments.clear();for(int i=0;i<5;++i){a.segments.emplace_back(i*100,100);b.segments.emplace_back(i*100,100);}
  std::vector<std::future<void>>first,second;
  for(int i=0;i<count;++i){first.push_back(std::async(std::launch::async,[&](){PortMeasure::LayoutSegments(&a.cache,&a.surface,a.style,&a.line,a.segments,a.next,true,true);}));second.push_back(std::async(std::launch::async,[&](){OriginalMeasure::LayoutSegments(&b.cache,&b.surface,b.style,&b.line,b.segments,b.next,true,true);}));}
  for(auto &future:first)future.get();
  for(auto &future:second)future.get();
  const auto order=[](const auto&x,const auto&y){return x.text<y.text;};std::sort(a.trace.events.begin(),a.trace.events.end(),order);std::sort(b.trace.events.begin(),b.trace.events.end(),order);
  if(!Same(a,b))return false;
 }
 return true;
}
bool MutationsAndFailures(){for(int fail=-1;fail<32;++fail){PortMeasure::Scene a;OriginalMeasure::Scene b;Set(a,0,1,3,0,0);Set(b,0,1,3,0,0);a.cache.mutate=&a.representation;b.cache.mutate=&b.representation;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortMeasure::LayoutSegments(&a.cache,&a.surface,a.style,&a.line,a.segments,a.next,true,true);}catch(const std::runtime_error&){ae=true;}try{OriginalMeasure::LayoutSegments(&b.cache,&b.surface,b.style,&b.line,b.segments,b.next,true,true);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b))return false;}
for(int fail=-1;fail<72;++fail){PortMeasure::Scene a;OriginalMeasure::Scene b;Set(a,0,0,3,0,0);Set(b,0,0,3,0,0);a.model.bidi=b.model.bidi=true;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{a.view.UpdateBidiData(a.model,a.style,&a.line);}catch(const std::runtime_error&){ae=true;}try{b.view.UpdateBidiData(b.model,b.style,&b.line);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_measure_reference(){if(!Segments()||!Bidi()||!ConcurrentWorkers()||!MutationsAndFailures())return false;std::puts("PASS original EditView segment measurement and bidi fonts/representation widths, actual concurrent workers, callback order, mutation and exceptions");return true;}


