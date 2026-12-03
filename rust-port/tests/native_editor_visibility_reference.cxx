#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortVisibility{
#include "editor_visibility_fixture.inc"
#include "notex_editor_visibility_ffi.h"
#include "notex_editor_visibility_method.inc"
}
namespace OriginalVisibility{
#include "editor_visibility_fixture.inc"
#include "notex_reference_editor_visibility.inc"
}
namespace{
template<typename E>void Configure(E&e,int position,int anchor,int geometry){e.range.caret=decltype(e.range.caret)(position,position%3);e.range.anchor=decltype(e.range.anchor)(anchor,anchor%3);e.xOffset=geometry%2?7:0;e.topLine=geometry%3;e.vs.block=geometry&1;e.view.imeCaretBlockOverride=geometry&2;e.wrapping=geometry&4;if(geometry==8)e.client=Scintilla::Internal::PRectangle(0,0,0,0);if(geometry==9)e.client=Scintilla::Internal::PRectangle(0,0,5.5,1);e.screen=geometry==9?1:7;}
template<typename E>auto Run(E&e,int options,int xp,int yp,int slop){typename E::PolicyType policy{{static_cast<Scintilla::CaretPolicy>(xp),slop},{static_cast<Scintilla::CaretPolicy>(yp),slop}};return e.XYScrollToMakeVisible(e.range,static_cast<typename E::OptionsType>(options),policy);}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size())return false;for(size_t i=0;i<a.trace.events.size();++i){if(a.trace.events[i].op!=b.trace.events[i].op||a.trace.events[i].value!=b.trace.events[i].value){std::fprintf(stderr,"visibility event%zu op%d/%d args%td/%td\n",i,a.trace.events[i].op,b.trace.events[i].op,a.trace.events[i].value,b.trace.events[i].value);return false;}}return true;}
bool Policies(){for(int xp=0;xp<32;++xp)for(int yp=0;yp<32;++yp)for(int options=0;options<8;++options)for(int slop:{-10,0,1,3,500})for(int position:{0,13,90})for(int anchor:{0,13,90}){PortVisibility::Editor a;OriginalVisibility::Editor b;const int geometry=(xp+yp+options)%10;Configure(a,position,anchor,geometry);Configure(b,position,anchor,geometry);const auto x=Run(a,options,xp,yp,slop);const auto y=Run(b,options,xp,yp,slop);if(x.xOffset!=y.xOffset||x.topLine!=y.topLine||!Same(a,b)){std::fprintf(stderr,"visibility policy%d/%d/%d/%d/%d/%d\n",xp,yp,options,slop,position,anchor);return false;}}return true;}
template<typename E>void Mutation(E*e){e->xOffset=11;e->topLine=4;e->vs.lineHeight=7;e->range.caret.position=45;e->range.anchor.position=10;e->vs.block=true;e->trace.mutate=nullptr;}
bool Failures(){for(int xp:{0,1,4,5,8,9,16,17,29})for(int yp:{0,1,4,5,8,9,16,17,29})for(int failure=-1;failure<14;++failure)for(bool mutate:{false,true}){PortVisibility::Editor a;OriginalVisibility::Editor b;Configure(a,90,13,1);Configure(b,90,13,1);a.trace.fail=b.trace.fail=failure;if(mutate){a.trace.mutate=Mutation<PortVisibility::Editor>;b.trace.mutate=Mutation<OriginalVisibility::Editor>;}bool at=false,bt=false;int ax=0,bx=0;ptrdiff_t ay=0,by=0;try{const auto value=Run(a,7,xp,yp,3);ax=value.xOffset;ay=value.topLine;}catch(const std::runtime_error&){at=true;}try{const auto value=Run(b,7,xp,yp,3);bx=value.xOffset;by=value.topLine;}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&(ax!=bx||ay!=by))||!Same(a,b)){std::fprintf(stderr,"visibility failure%d/%d/%d/%d\n",xp,yp,failure,mutate);return false;}}return true;}
bool MutationTimes(){for(int xp:{0,1,4,5,8,9,16,17,29})for(int yp:{0,1,4,5,8,9,16,17,29})for(int when=0;when<14;++when){PortVisibility::Editor a;OriginalVisibility::Editor b;Configure(a,90,13,1);Configure(b,90,13,1);a.trace.mutateAt=b.trace.mutateAt=when;a.trace.mutate=Mutation<PortVisibility::Editor>;b.trace.mutate=Mutation<OriginalVisibility::Editor>;const auto x=Run(a,7,xp,yp,3);const auto y=Run(b,7,xp,yp,3);if(x.xOffset!=y.xOffset||x.topLine!=y.topLine||!Same(a,b)){std::fprintf(stderr,"visibility mutation%d/%d/%d\n",xp,yp,when);return false;}}return true;}
}
extern "C" bool notex_compare_editor_visibility_reference(){if(!Policies()||!Failures()||!MutationTimes())return false;std::puts("PASS original full XYScrollToMakeVisible all slop/strict/jump/even/margin axes, live selection alias, tiny/empty rectangles and failures");return true;}

