#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortSurfaceGeometry{
#include "editor_surface_geometry_fixture.inc"
#include "notex_editor_surface_geometry_ffi.h"
#include "notex_editor_surface_geometry_methods.inc"
}
namespace OriginalSurfaceGeometry{
#include "editor_surface_geometry_fixture.inc"
#include "notex_reference_editor_surface_geometry.inc"
}
namespace{
struct Result{ptrdiff_t a=0,b=0;double x=0,y=0;bool operator==(const Result&o)const{return a==o.a&&b==o.b&&x==o.x&&y==o.y;}};
template<typename E>Result Run(E&e,int kind,int argument){using namespace Scintilla;using namespace Scintilla::Internal;Result result;switch(kind){case 0:{auto surface=e.CreateMeasurementSurface();if(surface){result.a=static_cast<int>(surface->technology);result.b=reinterpret_cast<ptrdiff_t>(surface->window);result.x=surface->mode;}break;}case 1:{auto surface=e.CreateDrawingSurface(reinterpret_cast<void*>(11),argument?std::optional<Technology>(static_cast<Technology>(argument-1)):std::nullopt);if(surface){result.a=static_cast<int>(surface->technology);result.b=reinterpret_cast<ptrdiff_t>(surface->window);result.x=surface->mode;result.y=reinterpret_cast<ptrdiff_t>(surface->drawing);}break;}case 2:result.a=e.WrapCount(argument);break;case 3:{auto point=e.LocationFromPosition(typename E::SelectionPositionType(10+argument,argument),static_cast<typename E::PointEndType>(argument%4));result.x=point.x;result.y=point.y;break;}case 4:result.a=e.XFromPosition(typename E::SelectionPositionType(10+argument,argument));break;case 5:{auto position=e.SPositionFromLocation(Point(argument*25,argument*20),argument&1,argument&2,argument&4);result.a=position.Position();result.b=position.VirtualSpace();break;}case 6:{auto position=e.SPositionFromLineX(argument*3,argument*2-1);result.a=position.Position();result.b=position.VirtualSpace();break;}case 7:result.a=e.LineFromLocation(Point(20,argument*13-5));break;case 8:result.a=e.DisplayFromPosition(argument*10);break;case 9:{auto range=e.RangeDisplayLine(argument);result.a=range.start;result.b=range.end;break;}case 10:result.a=e.StartEndDisplayLine(argument*2,argument%2);break;}return result;}
template<typename E>void Configure(E&e,int flags){if(flags&1)e.wMain.id=nullptr;e.technology=static_cast<Scintilla::Technology>((flags>>1)%3);e.view.nullLayout=flags&8;e.vs.lineHeight=flags&16?7:13;e.vs.textStart=flags&32?30:25;e.xOffset=flags%4;e.topLine=flags%7;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"surface geometry events%zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.a!=y.a||x.b!=y.b||!(x.rect==y.rect)||x.x!=y.x||x.y!=y.y){std::fprintf(stderr,"surface event%zu op%d/%d %td/%td,%td/%td\n",i,x.op,y.op,x.a,y.a,x.b,y.b);return false;}}return true;}
template<typename E>void Mutate(E*e){e->technology=Scintilla::Technology::DirectWriteRetain;e->wMain.id=reinterpret_cast<void*>(35);e->vs.textStart=31;e->vs.lineHeight=7;e->xOffset=8;e->topLine=4;e->client.top=5;e->trace.mutate=nullptr;}
bool Policies(){for(int kind=0;kind<11;++kind)for(int flags=0;flags<64;++flags)for(int argument=0;argument<8;++argument){PortSurfaceGeometry::Editor a;OriginalSurfaceGeometry::Editor b;Configure(a,flags);Configure(b,flags);PortSurfaceGeometry::activeTrace=&a.trace;const auto x=Run(a,kind,argument);OriginalSurfaceGeometry::activeTrace=&b.trace;const auto y=Run(b,kind,argument);if(!(x==y)||!Same(a,b)){std::fprintf(stderr,"surface policy%d/%d/%d\n",kind,flags,argument);return false;}}return true;}
bool Failures(){for(int kind=0;kind<11;++kind)for(int failure=-1;failure<40;++failure)for(bool mutate:{false,true}){if(kind==7)continue;PortSurfaceGeometry::Editor a;OriginalSurfaceGeometry::Editor b;a.trace.fail=b.trace.fail=failure;if(mutate){a.trace.mutate=Mutate<PortSurfaceGeometry::Editor>;b.trace.mutate=Mutate<OriginalSurfaceGeometry::Editor>;}bool at=false,bt=false;Result x,y;PortSurfaceGeometry::activeTrace=&a.trace;try{x=Run(a,kind,1);}catch(const std::runtime_error&){at=true;}OriginalSurfaceGeometry::activeTrace=&b.trace;try{y=Run(b,kind,1);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&!(x==y))||!Same(a,b)){std::fprintf(stderr,"surface fail%d/%d/%d\n",kind,failure,mutate);return false;}}return true;}
bool MutationTimes(){for(int kind=0;kind<11;++kind)for(int when=0;when<30;++when){PortSurfaceGeometry::Editor a;OriginalSurfaceGeometry::Editor b;a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutate<PortSurfaceGeometry::Editor>;b.trace.mutate=Mutate<OriginalSurfaceGeometry::Editor>;PortSurfaceGeometry::activeTrace=&a.trace;const auto x=Run(a,kind,1);OriginalSurfaceGeometry::activeTrace=&b.trace;const auto y=Run(b,kind,1);if(!(x==y)||!Same(a,b)){std::fprintf(stderr,"surface mutation%d/%d\n",kind,when);return false;}}return true;}
}
extern "C" bool notex_compare_editor_surface_geometry_reference(){if(!Policies()||!Failures()||!MutationTimes())return false;std::puts("PASS original Editor surface factories/technology/window guards, geometry coordinate policy, invalid hits/wrap/display ranges and reentrant ownership");return true;}
