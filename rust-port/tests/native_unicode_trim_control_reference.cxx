#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>
extern "C" int notex_unicode_native_classify(const unsigned char*,size_t)noexcept;
extern "C" int notex_unicode_native_draw_bytes(const unsigned char*,size_t)noexcept;
extern "C" int notex_scintilla_classify_utf8(const unsigned char*,size_t)noexcept;
namespace NotexUnicodeTrimFixture{
namespace Before{
constexpr unsigned char firstNonASCII=0x80;constexpr int UTF8MaskInvalid=8,UTF8MaskWidth=7;
int UTF8Classify(const unsigned char*,size_t)noexcept;
int UTF8Classify(const char*text,size_t len)noexcept{return UTF8Classify(reinterpret_cast<const unsigned char*>(text),len);}
#include "notex_reference_native_unicode_control.inc"
}
struct Range{ptrdiff_t start,end;bool Empty()const noexcept{return start==end;}};
struct SplitView{const char*segment1;size_t length1;const char*segment2;size_t length;};
struct Buffer{SplitView view;mutable unsigned reads=0;SplitView AllView()const noexcept{++reads;return view;}};
namespace Original{
struct Document{std::string_view bytes;char CharAt(ptrdiff_t p)const noexcept{return p>=0&&static_cast<size_t>(p)<bytes.size()?bytes[p]:0;}void TrimReplacement(std::string_view&,Range&)const noexcept;};
#include "notex_reference_document_trim_control.inc"
}
namespace Port{
struct Document{Buffer cb;void TrimReplacement(std::string_view&,Range&)const noexcept;};
#include "notex_document_trim_control_adapter.inc"
}
extern "C" bool notex_compare_unicode_trim_control_reference(){
 size_t cases=0;uint64_t random=593;
 for(unsigned first=0;first<256;++first)for(size_t len=0;len<5;++len){unsigned char bytes[4]={static_cast<unsigned char>(first),0x80,0xbf,0x85};if(Before::UTF8Classify(bytes,len)!=notex_unicode_native_classify(bytes,len)||Before::UTF8DrawBytes(reinterpret_cast<const char*>(bytes),len)!=notex_unicode_native_draw_bytes(bytes,len))return false;++cases;}
 if(notex_unicode_native_classify(nullptr,0)!=Before::UTF8Classify(static_cast<const unsigned char*>(nullptr),0))return false;
 for(int sample=0;sample<256;++sample){
  std::string bytes;for(int i=0;i<sample%73;++i){random=random*6364136223846793005ULL+1442695040888963407ULL;bytes+=static_cast<char>(random&3?random>>32:0);}
  for(size_t split=0;split<=bytes.size();++split){
   // Both segment pointers deliberately share an allocation while modelling
   // the second pointer's biased global index, as in SplitView.
   Port::Document p{{{bytes.data(),split,bytes.data(),bytes.size()},0}};Original::Document o{bytes};
   for(int kind=0;kind<8;++kind){std::string replacement=kind<4?bytes:std::string(16,'\0');if(kind==1)replacement+='x';if(kind==2)replacement.insert(0,"x");if(kind==3&&!replacement.empty())replacement[replacement.size()/2]^=1;Range a{0,static_cast<ptrdiff_t>(bytes.size())};if(kind==5)a.start=a.end;if(kind==6)a={-3,a.end+3};if(kind==7)a={a.end+3,-3};const bool expectsRead=!replacement.empty()&&a.start!=a.end;Range b=a;std::string_view av=replacement,bv=replacement;p.cb.reads=0;o.TrimReplacement(av,a);p.TrimReplacement(bv,b);if(av!=bv||a.start!=b.start||a.end!=b.end||p.cb.reads!=static_cast<unsigned>(expectsRead))return false;++cases;}
  }
 }
 SYSTEM_INFO info{};GetSystemInfo(&info);auto mem=static_cast<unsigned char*>(VirtualAlloc(nullptr,info.dwPageSize*2,MEM_COMMIT|MEM_RESERVE,PAGE_READWRITE));if(!mem)return false;DWORD old;if(!VirtualProtect(mem+info.dwPageSize,info.dwPageSize,PAGE_NOACCESS,&old)){VirtualFree(mem,0,MEM_RELEASE);return false;}auto end=mem+info.dwPageSize;for(int ch=0;ch<256;++ch){end[-1]=ch;if(Before::UTF8Classify(end-1,0)!=notex_unicode_native_classify(end-1,0))return false;++cases;}VirtualFree(mem,0,MEM_RELEASE);
 std::printf("Unicode overload and trim controller differential passed: %zu cases\n",cases);return true;
}
}
