#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <forward_list>
#include <memory>
#include <utility>
#include <vector>
namespace Sci{using Line=ptrdiff_t;}
namespace NotexPerLineMarkerFixture{
template<class T>struct SplitVector:std::vector<T>{ptrdiff_t Length()const noexcept{return static_cast<ptrdiff_t>(this->size());}};
namespace Original{
#include "notex_per_line_marker_classes.inc"
#include "notex_per_line_marker_typed_methods.inc"
#include "notex_reference_per_line_markers.inc"
}
namespace Port{
#include "notex_per_line_marker_classes.inc"
#include "notex_per_line_marker_typed_methods.inc"
#include "notex_per_line_markers_adapter.inc"
}
template<class A,class B>bool SameList(const A&a,const B&b){auto ia=a.mhList.begin();auto ib=b.mhList.begin();while(ia!=a.mhList.end()&&ib!=b.mhList.end()){if(ia->handle!=ib->handle||ia->number!=ib->number)return false;++ia;++ib;}return ia==a.mhList.end()&&ib==b.mhList.end();}
template<class List>bool PointerIdentity(const List&list,int which){auto p=list.GetMarkerHandleNumber(which);if(which<0)return !p;for(const auto&entry:list.mhList){if(which==0)return p==&entry;--which;}return !p;}
extern "C" bool notex_compare_per_line_markers_reference(){size_t cases=0;uint64_t random=4993;
 for(int sample=0;sample<256;++sample){Original::MarkerHandleSet a;Port::MarkerHandleSet b;const int length=sample%65;
  for(int i=0;i<length;++i){random=random*6364136223846793005ULL+1442695040888963407ULL;const int handle=(random>>32)%17,number=(random>>40)%32;a.InsertHandle(handle,number);b.InsertHandle(handle,number);}
  if(a.MarkValue()!=b.MarkValue())return false;
  for(int value=-3;value<length+4;++value){const auto x=a.GetMarkerHandleNumber(value);const auto y=b.GetMarkerHandleNumber(value);if(static_cast<bool>(x)!=static_cast<bool>(y)||(x&&(x->handle!=y->handle||x->number!=y->number))||!PointerIdentity(a,value)||!PointerIdentity(b,value)||a.Contains(value)!=b.Contains(value))return false;++cases;}
  for(int number=-1;number<33;++number)for(bool all:{false,true}){if(a.RemoveNumber(number,all)!=b.RemoveNumber(number,all)||!SameList(a,b)||a.MarkValue()!=b.MarkValue())return false;++cases;}
  for(int handle=-1;handle<18;++handle){a.RemoveHandle(handle);b.RemoveHandle(handle);if(!SameList(a,b))return false;++cases;}
 }
 for(int sample=0;sample<64;++sample){Original::LineMarkers a;Port::LineMarkers b;const size_t length=sample%25;a.markers.resize(length);b.markers.resize(length);
  for(size_t line=0;line<length;++line){random=random*6364136223846793005ULL+1442695040888963407ULL;if(random&1){a.markers[line]=std::make_unique<Original::MarkerHandleSet>();b.markers[line]=std::make_unique<Port::MarkerHandleSet>();for(int j=0;j<static_cast<int>((random>>24)%9);++j){const int handle=(random>>j)%32,number=(random>>(j+8))%32;a.markers[line]->InsertHandle(handle,number);b.markers[line]->InsertHandle(handle,number);}}}
  for(int handle=-3;handle<36;++handle){if(a.LineFromHandle(handle)!=b.LineFromHandle(handle))return false;++cases;}
  for(ptrdiff_t line=-3;line<static_cast<ptrdiff_t>(length)+4;++line){if(a.MarkValue(line)!=b.MarkValue(line))return false;for(int which=-2;which<12;++which){if(a.HandleFromLine(line,which)!=b.HandleFromLine(line,which)||a.NumberFromLine(line,which)!=b.NumberFromLine(line,which))return false;++cases;}for(int mask:{0,1,3,0xffff,static_cast<int>(0x80000000u),-1})if(a.MarkerNext(line,mask)!=b.MarkerNext(line,mask))return false;}
 }
 std::printf("PerLine marker genuine traversal/pointer/lookup differential passed: %zu cases\n",cases);return true;}
}
