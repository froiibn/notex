#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include "ScintillaTypes.h"
#include "Position.h"
extern "C" char notex_engine_style_at(bool,const void*,intptr_t,char(*)(const void*,intptr_t)noexcept)noexcept;
extern "C" bool notex_engine_has_line_index(int)noexcept;
namespace NotexEngineSelectorsReference {
using namespace Scintilla;struct Style{mutable int calls=0;char ValueAt(Sci::Position p)const noexcept{++calls;return static_cast<char>(p);}};struct LineVector{LineCharacterIndexType flag{};mutable int calls=0;LineCharacterIndexType LineCharacterIndex()const noexcept{++calls;return flag;}};
#define NOTEX_ENGINE_SELECTORS class CellBuffer{public:Style style;bool hasStyles=false;LineVector vector,*plv=&vector;char StyleAt(Sci::Position)const noexcept;bool MaintainingLineCharacterIndex()const noexcept;};
namespace Original{NOTEX_ENGINE_SELECTORS
#include "notex_reference_engine_selectors.inc"
}
namespace Port{NOTEX_ENGINE_SELECTORS
#include "notex_engine_selectors.inc"
}
}
extern "C" bool notex_compare_engine_selectors_reference(){using namespace NotexEngineSelectorsReference;size_t count=0;for(bool has:{false,true})for(int i=-131072;i<131072;++i){Original::CellBuffer a;Port::CellBuffer b;a.hasStyles=b.hasStyles=has;if(a.StyleAt(i)!=b.StyleAt(i)||a.style.calls!=b.style.calls)return false;++count;}for(int flag:{INT32_MIN,-1,0,1,2,3,INT32_MAX}){Original::CellBuffer a;Port::CellBuffer b;a.vector.flag=b.vector.flag=static_cast<Scintilla::LineCharacterIndexType>(flag);if(a.MaintainingLineCharacterIndex()!=b.MaintainingLineCharacterIndex()||a.vector.calls!=b.vector.calls)return false;++count;}std::printf("PASS engine selectors %zu original byte/null-style/lazy lookup and index projections\n",count);return true;}
