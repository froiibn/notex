#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaStructures.h"
#include "Geometry.h"
#include "Position.h"
namespace PortPrint{
#include "edit_view_print_fixture.inc"
#include "../engine/scintilla_edit_view_print_native.inc"
#include "../engine/scintilla_edit_view_print_methods.inc"
}
namespace OriginalPrint{
#include "edit_view_print_fixture.inc"
#include "notex_reference_edit_view_print.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"print event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.third!=y.third||x.real!=y.real||x.state!=y.state||x.text!=y.text||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom){std::fprintf(stderr,"print event %zu op%d/%d args%td/%td/%td/%td hash%llu/%llu\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second,static_cast<unsigned long long>(x.state),static_cast<unsigned long long>(y.state));return false;}}return true;}
bool Policies(){for(int colour=0;colour<6;++colour)for(bool draw:{false,true})for(bool wrap:{false,true})for(int first:{0,4,10,17,35})for(int last:{16,47})for(int height:{0,8,12,30,70})for(int magnify:{-2,0,4})for(bool numbers:{false,true}){PortPrint::Scene a;OriginalPrint::Scene b;a.view.printParameters.colourMode=b.view.printParameters.colourMode=static_cast<Scintilla::PrintOption>(colour);a.view.printParameters.magnification=b.view.printParameters.magnification=magnify;a.view.printParameters.wrapState=b.view.printParameters.wrapState=wrap?Scintilla::Wrap::Word:Scintilla::Wrap::None;if(!numbers){for(auto &margin:a.style.ms)margin.style=Scintilla::MarginType::Symbol;for(auto &margin:b.style.ms)margin.style=Scintilla::MarginType::Symbol;}const Scintilla::CharacterRangeFull range{first,last};const Scintilla::Rectangle rect{10,0,200,height};const auto x=a.view.FormatRange(draw,range,rect,&a.surface,&a.measure,a.model,a.style);const auto y=b.view.FormatRange(draw,range,rect,&b.surface,&b.measure,b.model,b.style);if(x!=y||!Same(a.trace,b.trace)){std::fprintf(stderr,"print case %d/%d/%d/%d/%d/%d/%d/%d result%td/%td\n",colour,draw,wrap,first,last,height,magnify,numbers,x,y);return false;}}return true;}
bool SharedSurfaceAndLargeLineNumbers(){for(bool shared:{false,true})for(ptrdiff_t offset:{ptrdiff_t(0),ptrdiff_t(1000000000),ptrdiff_t(1)<<60}){PortPrint::Scene a;OriginalPrint::Scene b;a.document.lineOffset=b.document.lineOffset=offset;const auto x=a.view.FormatRange(true,{4,47},{10,0,200,70},&a.surface,shared?&a.surface:&a.measure,a.model,a.style);const auto y=b.view.FormatRange(true,{4,47},{10,0,200,70},&b.surface,shared?&b.surface:&b.measure,b.model,b.style);if(x!=y||!Same(a.trace,b.trace))return false;}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);auto*printed=static_cast<decltype(&s.style)>(s.trace.printed);printed->lineHeight=9;printed->maxAscent=6.25;printed->styles[33].fore=Scintilla::Internal::ColourRGBA(0x12345678);s.trace.onDraw=nullptr;}
template<typename Scene>void Ensure(void *opaque){auto&s=*static_cast<Scene*>(opaque);auto*printed=static_cast<decltype(&s.style)>(s.trace.printed);printed->fixedColumnWidth=50;s.trace.onEnsure=nullptr;}
bool ReentrantFailures(){for(bool change:{false,true})for(int fail=-1;fail<110;++fail){PortPrint::Scene a;OriginalPrint::Scene b;if(change){a.trace.onDraw=Change<PortPrint::Scene>;b.trace.onDraw=Change<OriginalPrint::Scene>;a.trace.onEnsure=Ensure<PortPrint::Scene>;b.trace.onEnsure=Ensure<OriginalPrint::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;ptrdiff_t x=-1,y=-1;try{x=a.view.FormatRange(true,{4,47},{10,0,200,70},&a.surface,&a.measure,a.model,a.style);}catch(const std::runtime_error&){ae=true;}try{y=b.view.FormatRange(true,{4,47},{10,0,200,70},&b.surface,&b.measure,b.model,b.style);}catch(const std::runtime_error&){be=true;}if(ae!=be||x!=y||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_print_reference(){if(!Policies()||!SharedSurfaceAndLargeLineNumbers()||!ReentrantFailures())return false;std::puts("PASS original EditView printing colours/margins/page limits/wrapped pagination, returned positions and reentrant failures");return true;}
