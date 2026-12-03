#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>
#include "../../scintilla/src/Debugging.h"
#include "../../scintilla/src/Position.h"
#include "Selection.h"
#undef SELECTION_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/Selection.h"
#undef Scintilla
namespace NotexSelectionHeaderFixture{
namespace Original=NotexReferenceScintilla::Internal;
namespace Port=Scintilla::Internal;
constexpr Port::SelectionPosition invalid;
constexpr Port::SelectionPosition zero(0);
constexpr Port::SelectionPosition clamp(7,-19);
constexpr Port::SelectionPosition withVirtual(7,3);
constexpr Port::SelectionSegment ordered(Port::SelectionPosition(9,2),Port::SelectionPosition(3,4));
constexpr Port::SelectionRange rangeInvalid;
constexpr Port::SelectionRange rangeZero(0);
static_assert(invalid==Port::SelectionPosition(-1));static_assert(zero==Port::SelectionPosition(0,0));static_assert(clamp==Port::SelectionPosition(7,0));static_assert(zero<withVirtual);
static_assert(ordered==Port::SelectionSegment(Port::SelectionPosition(3,4),Port::SelectionPosition(9,2)));
static_assert(sizeof(Original::SelectionPosition)==sizeof(Port::SelectionPosition)&&sizeof(Original::SelectionSegment)==sizeof(Port::SelectionSegment)&&sizeof(Original::SelectionRange)==sizeof(Port::SelectionRange));
struct Raw{ptrdiff_t position,space;bool operator==(Raw b)const{return position==b.position&&space==b.space;}};
template<class P>Raw Read(P p){return {p.Position(),p.VirtualSpace()};}
template<class P>P Corrupt(ptrdiff_t position,ptrdiff_t space){static_assert(std::is_trivially_copyable_v<P> && sizeof(P)==sizeof(Raw));P p;const Raw raw{position,space};std::memcpy(static_cast<void*>(&p),&raw,sizeof(raw));return p;}
extern "C" bool notex_compare_selection_header_reference(){size_t cases=0;uint32_t random=67;
 for(ptrdiff_t position:{ptrdiff_t(-2),ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(1)<<35})for(ptrdiff_t space:{ptrdiff_t(-37),ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(29),ptrdiff_t(799999999)}){Original::SelectionPosition a(position,space);Port::SelectionPosition b(position,space);if(!(Read(a)==Read(b)))return false;++cases;
  for(int operation=0;operation<6;++operation)for(ptrdiff_t value:{ptrdiff_t(-37),ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(19),ptrdiff_t(1)<<35}){auto x=a;auto y=b;switch(operation){case 0:x.Reset();y.Reset();break;case 1:x.SetPosition(value);y.SetPosition(value);break;case 2:x.SetVirtualSpace(value);y.SetVirtualSpace(value);break;case 3:x.Add(value);y.Add(value);break;case 4:x.AddVirtualSpace(value);y.AddVirtualSpace(value);break;case 5:if(x.IsValid()!=y.IsValid())return false;break;}if(!(Read(x)==Read(y)))return false;++cases;}}
 for(size_t test=0;test<160000;++test){auto next=[&](){random=random*1664525+1013904223;return ptrdiff_t(static_cast<int32_t>(random));};const Raw first{next(),next()},second{next(),next()},third{next(),next()};const auto a=Corrupt<Original::SelectionPosition>(first.position,first.space),b=Corrupt<Original::SelectionPosition>(second.position,second.space),p=Corrupt<Original::SelectionPosition>(third.position,third.space);const auto x=Corrupt<Port::SelectionPosition>(first.position,first.space),y=Corrupt<Port::SelectionPosition>(second.position,second.space),q=Corrupt<Port::SelectionPosition>(third.position,third.space);
  if((a==b)!=(x==y)||(a!=b)!=(x!=y)||(a<b)!=(x<y)||a.IsValid()!=x.IsValid())return false;
  ++cases;
  Original::SelectionSegment os(a,b);Port::SelectionSegment ps(x,y);if(!(Read(os.start)==Read(ps.start))||!(Read(os.end)==Read(ps.end))||os.Length()!=ps.Length()||os.Empty()!=ps.Empty())return false;
  auto oe=os;auto pe=ps;oe.Extend(p);pe.Extend(q);if(!(Read(oe.start)==Read(pe.start))||!(Read(oe.end)==Read(pe.end)))return false;const auto subtract=next();const auto od=os.Subtract(subtract);const auto pd=ps.Subtract(subtract);if(!(Read(od.start)==Read(pd.start))||!(Read(od.end)==Read(pd.end)))return false;if((os==oe)!=(ps==pe))return false;cases+=4;
  Original::SelectionRange or1(a,b),or2(p,a);Port::SelectionRange pr1(x,y),pr2(q,x);if((or1==or2)!=(pr1==pr2)||(or1<or2)!=(pr1<pr2)||or1.Empty()!=pr1.Empty()||!(Read(or1.Start())==Read(pr1.Start()))||!(Read(or1.End())==Read(pr1.End())))return false;
  const auto osa=or1.AsSegment();const auto psa=pr1.AsSegment();if(!(Read(osa.start)==Read(psa.start))||!(Read(osa.end)==Read(psa.end)))return false;or1.ClearVirtualSpace();pr1.ClearVirtualSpace();if(!(Read(or1.caret)==Read(pr1.caret))||!(Read(or1.anchor)==Read(pr1.anchor)))return false;or1.Reset();pr1.Reset();if(!(Read(or1.caret)==Read(pr1.caret))||!(Read(or1.anchor)==Read(pr1.anchor)))return false;cases+=4;
 }
 std::printf("Selection header runtime/constexpr original differential passed: %zu cases\n",cases);return true;}
}

