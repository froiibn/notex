#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortBlockCaret{
#include "edit_view_block_caret_fixture.inc"
#include "../engine/scintilla_edit_view_block_caret_native.inc"
#include "../engine/scintilla_edit_view_block_caret_methods.inc"
}
namespace OriginalBlockCaret{
#include "edit_view_block_caret_fixture.inc"
#include "notex_reference_edit_view_block_caret.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size()){std::fprintf(stderr,"block caret event count %zu/%zu\n",a.events.size(),b.events.size());return false;}for(size_t i=0;i<a.events.size();++i){const auto&x=a.events[i];const auto&y=b.events[i];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real||x.rect.left!=y.rect.left||x.rect.top!=y.rect.top||x.rect.right!=y.rect.right||x.rect.bottom!=y.rect.bottom||x.text!=y.text){std::fprintf(stderr,"block caret event %zu op%d/%d args%td/%td\n",i,x.operation,y.operation,x.first,y.first);return false;}}return true;}
template<typename Scene>void Set(Scene&s,int mode){double position=0;for(size_t i=0;i<s.line.positions.size();++i){s.line.positions[i]=position;const bool combining=mode==3||(mode==1&&i%3==0)||(mode==2&&i%5<2);if(!combining)position+=5.25;}}
bool Policies(){for(int mode=0;mode<4;++mode)for(int sub:{0,1})for(int offset=0;offset<32;++offset)for(int x:{-20,0,30})for(double indent:{0.,5.75}){if(offset<sub*16||offset>=sub*16+16)continue;PortBlockCaret::Scene a;OriginalBlockCaret::Scene b;Set(a,mode);Set(b,mode);a.line.wrapIndent=b.line.wrapIndent=indent;PortBlockCaret::DrawBlockCaret(&a.surface,a.model,a.style,&a.line,sub,x,offset,100+offset,PortBlockCaret::PRectangle(0,1.25,100,20.75),PortBlockCaret::ColourRGBA(0x71345678));OriginalBlockCaret::DrawBlockCaret(&b.surface,b.model,b.style,&b.line,sub,x,offset,100+offset,OriginalBlockCaret::PRectangle(0,1.25,100,20.75),OriginalBlockCaret::ColourRGBA(0x71345678));if(!Same(a.trace,b.trace))return false;}return true;}
bool Failures(){for(int fail=-1;fail<100;++fail){PortBlockCaret::Scene a;OriginalBlockCaret::Scene b;Set(a,3);Set(b,3);a.trace.fail=b.trace.fail=fail;bool ae=false,be=false;try{PortBlockCaret::DrawBlockCaret(&a.surface,a.model,a.style,&a.line,0,5,7,107,PortBlockCaret::PRectangle(0,1.25,100,20.75),PortBlockCaret::ColourRGBA(0x71345678));}catch(const std::runtime_error&){ae=true;}try{OriginalBlockCaret::DrawBlockCaret(&b.surface,b.model,b.style,&b.line,0,5,7,107,OriginalBlockCaret::PRectangle(0,1.25,100,20.75),OriginalBlockCaret::ColourRGBA(0x71345678));}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(a.trace,b.trace))return false;}return true;}
}
extern "C" bool notex_compare_edit_view_block_caret_reference(){if(!Policies()||!Failures())return false;std::puts("PASS original EditView combining glyph block-caret extents, wrapped alignment and drawing exceptions");return true;}
