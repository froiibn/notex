#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortIndicators{
#include "edit_view_indicators_fixture.inc"
#include "../engine/scintilla_edit_view_indicators_native.inc"
#include "../engine/scintilla_edit_view_indicators_methods.inc"
}
namespace OriginalIndicators{
#include "edit_view_indicators_fixture.inc"
#include "notex_reference_edit_view_indicators.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"indicators event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.third!=y.third||x.flags!=y.flags){std::fprintf(stderr,"indicators event %zu op%d/%d args%td/%td/%td/%td\n",i,x.operation,y.operation,x.first,y.first,x.second,y.second);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int flags){s.style.braceHighlightIndicatorSet=flags&1;s.style.braceBadLightIndicatorSet=flags&2;s.model.bracesMatchStyle=flags&4?34:35;s.model.changeHistoryOption=flags&8?Scintilla::ChangeHistoryOption::Indicators:Scintilla::ChangeHistoryOption::Disabled;s.model.bidi=flags&16;if(flags&32)s.document.decorations->values.clear();}
bool Policies(){for(int flags=0;flags<64;++flags)for(bool under:{false,true})for(int sub:{0,1,2})for(int end:{8,16,20}){PortIndicators::Scene a;OriginalIndicators::Scene b;Set(a,flags);Set(b,flags);PortIndicators::DrawIndicators(&a.surface,a.model,a.style,&a.line,3,5,PortIndicators::PRectangle(0,1.25,100,20.75),sub,end,under,2);OriginalIndicators::DrawIndicators(&b.surface,b.model,b.style,&b.line,3,5,OriginalIndicators::PRectangle(0,1.25,100,20.75),sub,end,under,2);if(!Same(a.trace,b.trace)){std::fprintf(stderr,"indicators case %d/%d/%d/%d\n",flags,under,sub,end);return false;}}return true;}
template<typename Scene>void Change(void *opaque){auto&s=*static_cast<Scene*>(opaque);s.model.hoverIndicatorPos=112;s.model.changeHistoryOption=Scintilla::ChangeHistoryOption::Disabled;s.style.braceHighlightIndicatorSet=false;s.style.indicators[4].under=true;s.trace.onDraw=nullptr;}
bool ReentrantFailures(){for(bool change:{false,true})for(int fail=-1;fail<100;++fail){PortIndicators::Scene a;OriginalIndicators::Scene b;if(change){a.trace.onDraw=Change<PortIndicators::Scene>;b.trace.onDraw=Change<OriginalIndicators::Scene>;}a.trace.context=&a;b.trace.context=&b;a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortIndicators::DrawIndicators(&a.surface,a.model,a.style,&a.line,3,5,PortIndicators::PRectangle(0,1.25,100,20.75),0,20,true,2);}catch(const std::runtime_error&){ae=true;}try{OriginalIndicators::DrawIndicators(&b.surface,b.model,b.style,&b.line,3,5,OriginalIndicators::PRectangle(0,1.25,100,20.75),0,20,true,2);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_indicators_reference(){if(!Policies()||!ReentrantFailures())return false;std::puts("PASS original EditView decoration/brace/history indicator loops, native getter order and reentrant exceptions");return true;}
