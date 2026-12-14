#include <cstdint>
#include <cstdio>
#include <limits>
#include <tuple>
#include <vector>
namespace Sci{using Position=intptr_t;using Line=intptr_t;constexpr Position invalidPosition=-1;}
#define PLATFORM_ASSERT(condition) ((void)0)
extern "C" intptr_t notex_document_small_range(unsigned,intptr_t,intptr_t,intptr_t,intptr_t)noexcept;
extern "C" unsigned notex_document_small_dbcs(unsigned char,unsigned char)noexcept;
extern "C" intptr_t notex_document_line_length(const void*,intptr_t(*)(const void*,intptr_t)noexcept,intptr_t)noexcept;
extern "C" bool notex_document_range_query(Sci::Position,Sci::Position,Sci::Position,Sci::Position,int)noexcept;
namespace NotexDocumentSmallReference {
namespace Original{
#include "notex_reference_document_small_ranges.inc"
struct CharacterExtracted{unsigned character,widthBytes;CharacterExtracted(unsigned c,unsigned w):character(c),widthBytes(w){}
#include "notex_reference_document_small_dbcs.inc"
};
}
namespace Port{
#include "notex_document_small_ranges.inc"
struct CharacterExtracted{unsigned character,widthBytes;CharacterExtracted(unsigned c,unsigned w):character(c),widthBytes(w){}
#include "notex_document_small_dbcs.inc"
};
}
struct Cells{mutable int calls=0;mutable std::vector<intptr_t>trace;intptr_t LineStart(intptr_t line)const noexcept{trace.push_back(line);return line*31+(++calls);}};
// `LineStart(line + 1) - LineStart(line)` leaves the order of the two calls to the
// compiler, and MSVC chooses differently for x64 and ARM64. Cells counts its calls,
// so each order has its own exact length.
template<class Document>bool LineLengthMatches(intptr_t line){Document d;const auto length=d.LineLength(line);const std::vector<intptr_t>nextFirst{line+1,line},startFirst{line,line+1};return(d.cb.trace==nextFirst&&length==30)||(d.cb.trace==startFirst&&length==32);}
namespace Original{struct Document{Cells cb;Sci::Position LineLength(Sci::Line)const noexcept;};
#include "notex_reference_document_small_length.inc"
}
namespace Port{struct Document{Cells cb;Sci::Position LineLength(Sci::Line)const noexcept;};
#include "notex_document_small_length.inc"
}
}
extern "C" bool notex_compare_document_small_reference(){using namespace NotexDocumentSmallReference;const intptr_t values[]={INTPTR_MIN,INTPTR_MIN+1,-100,-2,-1,0,1,2,100,intptr_t(1)<<40,INTPTR_MAX-1,INTPTR_MAX};size_t cases=0;
 for(auto a:values)for(auto b:values)for(auto c:values)for(auto d:values){Original::Range x(a,b),y(c,d);Port::Range p(a,b),q(c,d);if((x==y)!=(p==q)||x.Valid()!=p.Valid()||x.Empty()!=p.Empty()||x.First()!=p.First()||x.Last()!=p.Last())return false;if(a<=b&&c<=d){Original::ForwardRange f(a,b),g(c,d);Port::ForwardRange h(a,b),i(c,d);if((f==g)!=(h==i)||f.Empty()!=h.Empty())return false;}++cases;}
 for(unsigned a=0;a<256;++a)for(unsigned b=0;b<256;++b){const auto x=Original::CharacterExtracted::DBCS(a,b);const auto y=Port::CharacterExtracted::DBCS(a,b);if(x.character!=y.character||x.widthBytes!=y.widthBytes)return false;++cases;}
 for(intptr_t line:{intptr_t(-1),intptr_t(0),intptr_t(1),intptr_t(9),intptr_t(99999),intptr_t(1)<<40}){if(!LineLengthMatches<Original::Document>(line)||!LineLengthMatches<Port::Document>(line)){std::fprintf(stderr,"Line length mismatch line %lld\n",static_cast<long long>(line));return false;}++cases;}
 std::printf("PASS document scalar ranges/DBCS/line length %zu original cases\n",cases);return true;}
