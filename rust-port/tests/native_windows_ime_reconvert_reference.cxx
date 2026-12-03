#define NOMINMAX
#include <windows.h>
#include <imm.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
namespace Sci{using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace NotexWindowsImeReconvertFixture {
using Event=std::tuple<int,int64_t,int64_t>;
struct State{bool valid=true,query=true;unsigned int caret=1;LONG composition=2;int target=0;std::vector<Event> events;std::function<void(int,bool)> hook;void Tick(int op,int64_t a=0,int64_t b=0,bool canThrow=true){events.emplace_back(op,a,b);if(hook)hook(op,canThrow);}};
State *state=nullptr;
std::wstring StringDecode(std::string_view text,int page){state->Tick(0,page,text.size());return std::wstring((text.size()+(page==932?1:0))/(page==932?2:1),L'x');}
std::string StringEncode(std::wstring_view text,int page){state->Tick(1,page,text.size());return std::string(text.size()*(page==932?2:1),'x');}
void *PtrFromSPtr(LPARAM value){return reinterpret_cast<void *>(value);}
class IMContext{bool valid;public:explicit IMContext(HWND)noexcept:valid(state->valid){state->Tick(2,valid,0,false);}~IMContext(){if(valid)state->Tick(3,0,0,false);}explicit operator bool()const noexcept{return valid;}BOOL SetCompositionString(DWORD flag,void *data,DWORD size)const noexcept{state->Tick(4,flag,size,false);auto *rc=static_cast<RECONVERTSTRING *>(data);switch(state->target){case 1:rc->dwTargetStrOffset=0;rc->dwTargetStrLen=0;break;case 2:rc->dwTargetStrOffset=2;rc->dwTargetStrLen=1;break;case 3:rc->dwTargetStrOffset=3;rc->dwTargetStrLen=2;break;case 4:rc->dwTargetStrOffset=(rc->dwStrLen+1)*2;rc->dwTargetStrLen=2;break;case 5:rc->dwTargetStrOffset=0;rc->dwTargetStrLen=0xffffffff;break;}return state->query;}LONG GetCompositionStringLength(DWORD flag)const noexcept{state->Tick(5,flag,0,false);return state->composition;}unsigned int GetImeCaretPos()const noexcept{state->Tick(6,state->caret,0,false);return state->caret;}};
struct StubPosition{Sci::Position value;Sci::Position Position()const noexcept{return value;}};
struct SelectionRange{Sci::Position start=0,end=0;SelectionRange()=default;explicit SelectionRange(Sci::Position p):start(p),end(p){}SelectionRange(Sci::Position a,Sci::Position b):start(a),end(b){}StubPosition Start()const noexcept{return {start};}StubPosition End()const noexcept{return {end};}};
struct Selection{std::vector<SelectionRange> ranges{{2,4},{15,17}};const SelectionRange &RangeMain()const{return ranges.front();}SelectionRange &Range(size_t i){return ranges[i];}size_t Count()const noexcept{return ranges.size();}};
struct Doc{int lineWidth=8,page=1252;bool tentative=false,invalid=false;std::function<void()> mutation;Sci::Line SciLineFromPosition(Sci::Position p)const noexcept{return p/10;}Sci::Line LineFromPosition(Sci::Position p)const noexcept{return p/10;}Sci::Position LineStart(Sci::Line line)const noexcept{return line*10;}Sci::Position LineEnd(Sci::Line line)const noexcept{return line*10+lineWidth;}Sci::Position LineEndPosition(Sci::Position p)const noexcept{return LineEnd(p/10);}bool DeleteChars(Sci::Position p,Sci::Position n){state->Tick(7,p,n);if(p>=0&&n>0&&mutation)mutation();return p>=0&&n>0;}bool TentativeActive()const noexcept{return tentative;}Sci::Position GetRelativePositionUTF16(Sci::Position p,Sci::Position offset)const noexcept{state->Tick(8,p,offset,false);return invalid?-1:p+offset*(page==932?2:1);}Sci::Position CountUTF16(Sci::Position start,Sci::Position end)const noexcept{state->Tick(9,start,end,false);return (end-start)/(page==932?2:1);}};
struct Base{Doc document;Doc *pdoc=&document;Selection sel;bool inOverstrike=false;Sci::Position current=3;HWND MainHWND()const noexcept{return nullptr;}int CodePageOfDocument()const noexcept{state->Tick(10,document.page,0,false);return document.page;}std::string RangeText(Sci::Position start,Sci::Position end)const{state->Tick(11,start,end);return std::string(static_cast<size_t>(end-start),'x');}Sci::Position CurrentPosition()const noexcept{return current;}};
#define DECLARE_WINDOW struct ScintillaWin:Base{LRESULT ImeOnReconvert(LPARAM);LRESULT ImeOnDocumentFeed(LPARAM)const;};
namespace Original{DECLARE_WINDOW
#include "notex_reference_windows_ime_reconvert.inc"
}
namespace Port{DECLARE_WINDOW
#include "notex_windows_ime_reconvert_adapter.inc"
}
struct Result{std::vector<Event> events;std::array<uint64_t,64> bytes;std::vector<std::pair<Sci::Position,Sci::Position>> ranges;std::string error;LRESULT result=0;bool operator==(const Result &b)const{return events==b.events&&bytes==b.bytes&&ranges==b.ranges&&error==b.error&&result==b.result;}};
template<class D>Result Run(bool feed,int flags,int sample,int target,int action,int failure){D d;State runtime;state=&runtime;runtime.valid=flags&1;runtime.query=flags&2;runtime.caret=flags&4?0xffffffffu:1u;runtime.composition=flags&8?-1:2;runtime.target=target;d.document.tentative=flags&16;d.document.invalid=flags&32;d.document.lineWidth=flags&64?0:8;d.inOverstrike=flags&128;d.document.page=flags&256?932:1252;switch(sample){case 1:d.sel.ranges[0]={2,12};break;case 2:d.sel.ranges[0]={8,9};break;case 3:d.sel.ranges[0]={0,0};break;case 4:d.sel.ranges[0]={12,16};d.current=15;break;}
	Result r;r.bytes.fill(0xa7a7a7a7a7a7a7a7ull);int count=0;runtime.hook=[&](int op,bool canThrow){if(canThrow&&count++==failure)throw std::runtime_error("reconvert");if(action==3&&op==4)d.document.page=1252;};d.document.mutation=[&](){if(action==1&&d.sel.ranges.size()==2)d.sel.ranges.emplace_back(26,28);if(action==2)d.inOverstrike=true;};
	try{const LPARAM pointer=flags&512?0:reinterpret_cast<LPARAM>(r.bytes.data());r.result=feed?d.ImeOnDocumentFeed(pointer):d.ImeOnReconvert(pointer);}catch(const std::exception &e){r.error=e.what();}r.events=runtime.events;for(const auto &range:d.sel.ranges)r.ranges.emplace_back(range.start,range.end);state=nullptr;return r;
}
extern "C" bool notex_compare_windows_ime_reconvert_reference(){size_t cases=0;for(bool feed:{false,true})for(int flags=0;flags<1024;++flags)for(int sample=0;sample<5;++sample)for(int target=0;target<6;++target)for(int action=0;action<4;++action)for(int failure:{-1,0,3,8}){if(!(Run<Original::ScintillaWin>(feed,flags,sample,target,action,failure)==Run<Port::ScintillaWin>(feed,flags,sample,target,action,failure))){std::fprintf(stderr,"IME reconvert mismatch %d %d %d %d %d %d\n",feed,flags,sample,target,action,failure);return false;}++cases;}std::printf("Windows IME reconvert/feed original differential passed: %zu cases\n",cases);return true;}
}
