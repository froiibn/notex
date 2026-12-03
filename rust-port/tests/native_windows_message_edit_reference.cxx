#define NOMINMAX
#include <windows.h>
#include <richedit.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsMessageEditFixture{
namespace Sci{using Position=ptrdiff_t;}
using uptr_t=uintptr_t;using sptr_t=intptr_t;using Event=std::tuple<int,ptrdiff_t,ptrdiff_t>;
std::function<void(int,ptrdiff_t,ptrdiff_t)> event;

struct SelectionPosition{ptrdiff_t value;ptrdiff_t Position()const{return value;}};
struct Selection{enum class SelTypes{stream,rectangle};SelTypes selType=SelTypes::rectangle;};
struct Doc{ptrdiff_t length=900;ptrdiff_t Length()const{event(2,0,0);return length;}ptrdiff_t LineFromPosition(ptrdiff_t p)const{event(3,p,0);return p/8;}};
struct Base{Doc document;Doc *pdoc=&document;Selection sel;ptrdiff_t start=0,end=0;SelectionPosition SelectionStart()noexcept{event(0,0,0);return {start};}SelectionPosition SelectionEnd()noexcept{event(1,0,0);return {end};}void SetSelection(ptrdiff_t caret,ptrdiff_t anchor){event(4,caret,anchor);start=std::min(caret,anchor);end=std::max(caret,anchor);}void EnsureCaretVisible(){event(5,0,0);}static ptrdiff_t PositionFromUPtr(uptr_t p){return static_cast<ptrdiff_t>(p);}static void *PtrFromUPtr(uptr_t p){return reinterpret_cast<void *>(p);}static void *PtrFromSPtr(sptr_t p){return reinterpret_cast<void *>(p);}};
#define DECLARE_EDIT struct ScintillaWin:Base{sptr_t EditMessage(unsigned int,uptr_t,sptr_t);};
namespace Original{DECLARE_EDIT
#include "notex_reference_windows_message_edit.inc"
}
namespace Port{DECLARE_EDIT
#include "notex_windows_message_edit_adapter.inc"
}
struct Result{std::vector<Event> events;std::string error;std::vector<ptrdiff_t> fields;sptr_t result=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields&&result==b.result;}};
template<class D>Result Run(UINT message,ptrdiff_t start,ptrdiff_t end,ptrdiff_t wvalue,ptrdiff_t lvalue,int flags,int fault){D d;Result r;d.start=start;d.end=end;DWORD first=0xaabbccdd,second=0x11223344;CHARRANGE range{static_cast<LONG>(wvalue),static_cast<LONG>(lvalue)};uptr_t w=static_cast<uptr_t>(wvalue);sptr_t l=lvalue;
 if(message==EM_GETSEL){w=flags&1?reinterpret_cast<uptr_t>(&first):0;l=flags&2?reinterpret_cast<sptr_t>(flags&4?&first:&second):0;}if(message==EM_EXGETSEL||message==EM_EXSETSEL)l=flags&1?reinterpret_cast<sptr_t>(&range):0;int counter=0;
 event=[&](int op,ptrdiff_t a,ptrdiff_t b){r.events.emplace_back(op,a,b);if(op>=2&&counter++==fault)throw std::runtime_error("edit message operation");if(op==5&&flags&8){d.start=17;d.end=23;}};
 try{r.result=d.EditMessage(message,w,l);}catch(const std::exception &e){r.error=e.what();}
 // Final MAKELRESULT arguments are two independent noexcept pure getters; C++
 // operand evaluation order differs between GNU and MSVC. Normalize only that pair.
 if(message==EM_GETSEL&&r.events.size()>=2){auto first=r.events.end()-2;if(std::get<0>(*first)==1&&std::get<0>(*(first+1))==0)std::iter_swap(first,first+1);}
 r.fields={d.start,d.end,static_cast<int>(d.sel.selType),first,second,range.cpMin,range.cpMax};return r;
}
extern "C" bool notex_compare_windows_message_edit_reference(){size_t cases=0;for(UINT message:{UINT(0),UINT(EM_LINEFROMCHAR),UINT(EM_EXLINEFROMCHAR),UINT(EM_GETSEL),UINT(EM_EXGETSEL),UINT(EM_SETSEL),UINT(EM_EXSETSEL)})for(ptrdiff_t start:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(0x8001),ptrdiff_t(1)<<35})for(ptrdiff_t end:{ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(0xfffd),ptrdiff_t(1)<<36})for(ptrdiff_t w:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(9),ptrdiff_t(1)<<35})for(ptrdiff_t l:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(17),ptrdiff_t(1)<<35})for(int flags=0;flags<16;++flags)for(int fault=-1;fault<4;++fault){if(!(Run<Original::ScintillaWin>(message,start,end,w,l,flags,fault)==Run<Port::ScintillaWin>(message,start,end,w,l,flags,fault))){std::fprintf(stderr,"edit message mismatch message=%x start=%lld end=%lld w=%lld l=%lld flags=%d fault=%d\n",message,(long long)start,(long long)end,(long long)w,(long long)l,flags,fault);return false;}++cases;}std::printf("Windows edit message original differential passed: %zu cases\n",cases);return true;}
}

