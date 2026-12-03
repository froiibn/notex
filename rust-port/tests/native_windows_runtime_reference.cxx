#define NOMINMAX
#include <windows.h>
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
namespace NotexWindowsRuntimeFixtureState {std::function<size_t(int,size_t,size_t)> call;}
UINT_PTR NotexWindowsRuntimeSetTimer(HWND,UINT_PTR id,UINT ms,TIMERPROC){return NotexWindowsRuntimeFixtureState::call(0,id,ms);}
UINT_PTR NotexWindowsRuntimeCoalesced(HWND,UINT_PTR id,UINT ms,TIMERPROC,ULONG tolerance){NotexWindowsRuntimeFixtureState::call(1,tolerance,0);return NotexWindowsRuntimeFixtureState::call(0,id,ms);}
BOOL NotexWindowsRuntimeKillTimer(HWND,UINT_PTR id){return static_cast<BOOL>(NotexWindowsRuntimeFixtureState::call(2,id,0));}
BOOL NotexWindowsRuntimePostMessage(HWND,UINT msg,WPARAM,LPARAM){return static_cast<BOOL>(NotexWindowsRuntimeFixtureState::call(3,msg,0));}
HWND NotexWindowsRuntimeSetCapture(HWND){NotexWindowsRuntimeFixtureState::call(4,0,0);return nullptr;}
BOOL NotexWindowsRuntimeReleaseCapture(){return static_cast<BOOL>(NotexWindowsRuntimeFixtureState::call(5,0,0));}
BOOL NotexWindowsRuntimeTrackMouseEvent(TRACKMOUSEEVENT *p){NotexWindowsRuntimeFixtureState::call(6,p->cbSize,p->dwFlags);return static_cast<BOOL>(NotexWindowsRuntimeFixtureState::call(7,p->dwHoverTime,reinterpret_cast<size_t>(p->hwndTrack)));}
HCURSOR NotexWindowsRuntimeSetCursor(HCURSOR p){NotexWindowsRuntimeFixtureState::call(8,reinterpret_cast<size_t>(p),0);return nullptr;}
#define SetTimer NotexWindowsRuntimeSetTimer
#define KillTimer NotexWindowsRuntimeKillTimer
#undef PostMessage
#define PostMessage NotexWindowsRuntimePostMessage
#define TrackMouseEvent NotexWindowsRuntimeTrackMouseEvent
#define SetCapture NotexWindowsRuntimeSetCapture
#define ReleaseCapture NotexWindowsRuntimeReleaseCapture
#define SetCursor NotexWindowsRuntimeSetCursor
namespace NotexWindowsRuntimeFixture {
namespace Sci {using Position=ptrdiff_t;}
using uptr_t=uintptr_t;using IdlerID=void *;
enum class TickReason {caret,scroll,widen,dwell,platform};enum class WorkItems{none,style,updateUI};enum class Element{List,ListBack,ListSelected,ListSelectedBack};
constexpr int SC_WORK_IDLE=5002;

using Event=std::tuple<int,size_t,size_t>;
size_t ColourFromSys(int index){return NotexWindowsRuntimeFixtureState::call(9,index,0);}
struct ViewStyle{std::array<size_t,4> colors{};bool SetElementBase(Element e,size_t color){NotexWindowsRuntimeFixtureState::call(10,static_cast<size_t>(e),color);auto &old=colors[static_cast<size_t>(e)];bool changed=old!=color;old=color;return changed;}};
struct Editor{void QueueIdleWork(WorkItems item,Sci::Position upTo){NotexWindowsRuntimeFixtureState::call(11,static_cast<size_t>(item),static_cast<size_t>(upTo));}void IdleWork(){NotexWindowsRuntimeFixtureState::call(12,0,0);}};
struct Base:Editor{decltype(&NotexWindowsRuntimeCoalesced) SetCoalescableTimerFn=nullptr;enum{fineTimerStart=3,idleTimerID=2};std::array<UINT_PTR,5> timers{};struct{bool state=false;IdlerID idlerID=nullptr;}idler;bool styleIdleInQueue=false,mouseDownCaptures=true,capturedMouse=false,trackedMouseLeave=false,cursorIsHidden=false;int typingWithoutCursor=1;ViewStyle vs;HWND MainHWND()const{return reinterpret_cast<HWND>(17);}void Redraw(){NotexWindowsRuntimeFixtureState::call(13,0,0);}};
#define DECLARE_RUNTIME struct ScintillaWin:Base {void FineTickerStart(TickReason,int,int);void FineTickerCancel(TickReason);bool SetIdle(bool);void QueueIdleWork(WorkItems,Sci::Position);void IdleWork();void SetMouseCapture(bool);void SetTrackMouseLeaveEvent(bool)noexcept;void HideCursorIfPreferred()noexcept;void UpdateBaseElements();};
namespace Original {DECLARE_RUNTIME
#include "notex_reference_windows_runtime.inc"
}
namespace Port {DECLARE_RUNTIME
#include "notex_windows_runtime_adapter.inc"
}
struct Result{std::vector<Event> events;std::vector<size_t> fields;std::string error;bool result=false;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&error==b.error&&result==b.result;}};
template<class D>Result Run(int kind,int flags,int reason,int value,int action,int fault){D d;Result r;d.timers.fill(flags&1?99:0);d.idler.state=flags&2;d.idler.idlerID=reinterpret_cast<IdlerID>(size_t(flags&4?71:0));d.styleIdleInQueue=flags&8;d.mouseDownCaptures=flags&16;d.capturedMouse=flags&32;d.trackedMouseLeave=flags&64;d.cursorIsHidden=flags&128;d.typingWithoutCursor=flags&256?0:1;d.vs.colors.fill(flags&512?0:108);d.SetCoalescableTimerFn=flags&1024?&NotexWindowsRuntimeCoalesced:nullptr;int count=0;
 NotexWindowsRuntimeFixtureState::call=[&](int op,size_t a,size_t b)->size_t{r.events.emplace_back(op,a,b);if(count++==fault&&kind!=6&&kind!=7)throw std::runtime_error("runtime failure");if(action==1&&op==11)d.styleIdleInQueue=true;if(action==2&&op==0){d.idler.state=true;d.idler.idlerID=reinterpret_cast<IdlerID>(73);}if(action==3&&op==4)d.capturedMouse=false;if(action==4&&op==2)d.timers[reason]=711;if(op==0)return flags&2048?123:0;if(op==9)return a+100;if(op==3)return flags&2048?1:0;return 0;};
 try{for(int repeat=0;repeat<2;++repeat)switch(kind){case 0:d.FineTickerStart(static_cast<TickReason>(reason),value,value);break;case 1:d.FineTickerCancel(static_cast<TickReason>(reason));break;case 2:r.result=d.SetIdle(value!=0);break;case 3:d.QueueIdleWork(static_cast<WorkItems>(reason%3),static_cast<Sci::Position>(value)*(Sci::Position(1)<<34));break;case 4:d.IdleWork();break;case 5:d.SetMouseCapture(value!=0);break;case 6:d.SetTrackMouseLeaveEvent(value!=0);break;case 7:d.HideCursorIfPreferred();break;case 8:d.UpdateBaseElements();break;}}
 catch(const std::exception &e){r.error=e.what();}r.fields.assign(d.timers.begin(),d.timers.end());r.fields.insert(r.fields.end(),{d.idler.state,reinterpret_cast<size_t>(d.idler.idlerID),d.styleIdleInQueue,d.mouseDownCaptures,d.capturedMouse,d.trackedMouseLeave,d.cursorIsHidden});r.fields.insert(r.fields.end(),d.vs.colors.begin(),d.vs.colors.end());return r;
}
extern "C" bool notex_compare_windows_runtime_reference(){size_t cases=0;for(int kind=0;kind<9;++kind)for(int flags=0;flags<4096;flags+=17)for(int reason=0;reason<5;++reason)for(int value:{-1,0,10})for(int action=0;action<5;++action)for(int fault=-1;fault<9;++fault){if(!(Run<Original::ScintillaWin>(kind,flags,reason,value,action,fault)==Run<Port::ScintillaWin>(kind,flags,reason,value,action,fault))){std::fprintf(stderr,"runtime mismatch %d %d %d %d %d %d\n",kind,flags,reason,value,action,fault);return false;}++cases;}std::printf("Windows timer/idle/capture original differential passed: %zu cases\n",cases);return true;}
}

