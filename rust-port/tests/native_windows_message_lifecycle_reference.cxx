#define NOMINMAX
#include <windows.h>
#include <imm.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsMessageLifecycleFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;DWORD tick=0;}
BOOL NotexWindowsMessageLifecycleIsChild(HWND a,HWND b){return static_cast<BOOL>(NotexWindowsMessageLifecycleFixtureState::call(0,reinterpret_cast<ptrdiff_t>(a),reinterpret_cast<ptrdiff_t>(b)));}
LRESULT NotexWindowsMessageLifecycleDef(HWND,UINT m,WPARAM w,LPARAM l){NotexWindowsMessageLifecycleFixtureState::call(1,m,w);NotexWindowsMessageLifecycleFixtureState::call(2,l,0);return l^0x1234;}
DWORD NotexWindowsMessageLifecycleWait(DWORD n,const HANDLE *ptr,BOOL all,DWORD ms,DWORD mask){NotexWindowsMessageLifecycleFixtureState::call(3,n,mask);if(ptr||all||ms)throw std::runtime_error("unexpected wait shape");return static_cast<DWORD>(NotexWindowsMessageLifecycleFixtureState::call(4,0,0));}
DWORD NotexWindowsMessageLifecycleTick(){NotexWindowsMessageLifecycleFixtureState::call(5,0,0);return NotexWindowsMessageLifecycleFixtureState::tick;}
BOOL NotexWindowsMessageLifecyclePost(HWND,UINT m,WPARAM w,LPARAM l){NotexWindowsMessageLifecycleFixtureState::call(6,m,w);NotexWindowsMessageLifecycleFixtureState::call(7,l,0);return FALSE;}
#define IsChild NotexWindowsMessageLifecycleIsChild
#undef DefWindowProc
#define DefWindowProc NotexWindowsMessageLifecycleDef
#define MsgWaitForMultipleObjects NotexWindowsMessageLifecycleWait
#define GetTickCount NotexWindowsMessageLifecycleTick
#undef PostMessage
#define PostMessage NotexWindowsMessageLifecyclePost
namespace NotexWindowsMessageLifecycleFixture{
using uptr_t=uintptr_t;using sptr_t=intptr_t;constexpr int SC_WIN_IDLE=5001,SC_WORK_IDLE=5002;enum class IMEInteraction{Windowed,Inline};
struct Window{HWND id;};HWND HwndFromWindow(Window w){NotexWindowsMessageLifecycleFixtureState::call(8,reinterpret_cast<ptrdiff_t>(w.id),0);return w.id;}
struct IMContext{bool valid;explicit IMContext(HWND){valid=NotexWindowsMessageLifecycleFixtureState::call(9,0,0)!=0;}~IMContext(){NotexWindowsMessageLifecycleFixtureState::call(10,valid,0);}explicit operator bool()const{return valid;}void Notify(bool finish){NotexWindowsMessageLifecycleFixtureState::call(11,finish,0);}};
struct Base{struct{Window wCallTip{reinterpret_cast<HWND>(44)};}ct;struct{bool state=false;}idler;IMEInteraction imeInteraction=IMEInteraction::Windowed;bool focus=false;HWND MainHWND()const{return reinterpret_cast<HWND>(17);}void SetFocusState(bool on){NotexWindowsMessageLifecycleFixtureState::call(12,on,0);focus=on;}BOOL DestroySystemCaret(){NotexWindowsMessageLifecycleFixtureState::call(13,0,0);return FALSE;}BOOL CreateSystemCaret(){NotexWindowsMessageLifecycleFixtureState::call(14,0,0);return FALSE;}void ToggleHanja(){NotexWindowsMessageLifecycleFixtureState::call(15,0,0);}sptr_t ImeOnReconvert(LPARAM p){NotexWindowsMessageLifecycleFixtureState::call(16,p,0);return 71;}sptr_t ImeOnDocumentFeed(LPARAM p){NotexWindowsMessageLifecycleFixtureState::call(17,p,0);return 73;}bool KoreanIME(){return NotexWindowsMessageLifecycleFixtureState::call(18,0,0)!=0;}void ImeStartComposition(){NotexWindowsMessageLifecycleFixtureState::call(19,0,0);}void ImeEndComposition(){NotexWindowsMessageLifecycleFixtureState::call(20,0,0);}sptr_t HandleCompositionInline(uptr_t w,sptr_t p){NotexWindowsMessageLifecycleFixtureState::call(21,w,p);return 79;}sptr_t HandleCompositionWindowed(uptr_t w,sptr_t p){NotexWindowsMessageLifecycleFixtureState::call(22,w,p);return 83;}bool Idle(){return NotexWindowsMessageLifecycleFixtureState::call(23,0,0)!=0;}bool SetIdle(bool on){NotexWindowsMessageLifecycleFixtureState::call(24,on,0);idler.state=on;return on;}void IdleWork(){NotexWindowsMessageLifecycleFixtureState::call(25,0,0);}};
#define DECLARE_LIFECYCLE struct ScintillaWin:Base{sptr_t FocusMessage(unsigned int,uptr_t,sptr_t);sptr_t IMEMessage(unsigned int,uptr_t,sptr_t);sptr_t IdleMessage(unsigned int,uptr_t,sptr_t);};
namespace Original{DECLARE_LIFECYCLE
#include "notex_reference_windows_message_lifecycle.inc"
}
namespace Port{DECLARE_LIFECYCLE
#include "notex_windows_message_lifecycle_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::string error;sptr_t result=0;bool focus=false,idle=false;int interaction=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&result==b.result&&focus==b.focus&&idle==b.idle&&interaction==b.interaction;}};
template<class D>Result Run(int kind,UINT message,uptr_t w,sptr_t l,int flags,DWORD tick,int fault){D d;Result r;d.imeInteraction=flags&1?IMEInteraction::Inline:IMEInteraction::Windowed;d.idler.state=flags&2;NotexWindowsMessageLifecycleFixtureState::tick=tick;int count=0;
 NotexWindowsMessageLifecycleFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(op!=10&&count++==fault)throw std::runtime_error("message lifecycle operation");if(op==0)return flags&4?1:0;if(op==4)return flags&8?WAIT_TIMEOUT:WAIT_OBJECT_0;if(op==9)return flags&16?1:0;if(op==18){if(flags&64)d.imeInteraction=IMEInteraction::Inline;return flags&32?1:0;}if(op==23)return flags&4?1:0;return 0;};
 try{switch(kind){case 0:r.result=d.FocusMessage(message,w,l);break;case 1:r.result=d.IMEMessage(message,w,l);break;case 2:r.result=d.IdleMessage(message,w,l);break;}}catch(const std::exception &e){r.error=e.what();}r.focus=d.focus;r.idle=d.idler.state;r.interaction=static_cast<int>(d.imeInteraction);return r;}
extern "C" bool notex_compare_windows_message_lifecycle_reference(){size_t cases=0;const std::vector<std::vector<UINT>> messages={{0,WM_KILLFOCUS,WM_SETFOCUS},{0,WM_INPUTLANGCHANGE,WM_INPUTLANGCHANGEREQUEST,WM_IME_KEYDOWN,WM_IME_REQUEST,WM_IME_STARTCOMPOSITION,WM_IME_ENDCOMPOSITION,WM_IME_COMPOSITION,WM_IME_SETCONTEXT,WM_IME_NOTIFY},{0,SC_WIN_IDLE,SC_WORK_IDLE}};
 for(int kind=0;kind<3;++kind)for(UINT message:messages[kind])for(uptr_t w:{uptr_t(0),uptr_t(4),uptr_t(7),uptr_t(19),uptr_t(44),uptr_t(99),uptr_t(1)<<32})for(sptr_t l:{sptr_t(0),sptr_t(1),sptr_t(-1),sptr_t(0x80000000),sptr_t(0x1abcdef01)})for(int flags=0;flags<128;flags+=3)for(DWORD tick:{DWORD(0),DWORD(49),DWORD(50),DWORD(51),DWORD(100),DWORD(0xffffffff)})for(int fault=-1;fault<8;++fault){if(!(Run<Original::ScintillaWin>(kind,message,w,l,flags,tick,fault)==Run<Port::ScintillaWin>(kind,message,w,l,flags,tick,fault))){std::fprintf(stderr,"message lifecycle mismatch kind=%d message=%x w=%llu l=%lld flags=%d tick=%lu fault=%d\n",kind,message,(unsigned long long)w,(long long)l,flags,tick,fault);
 return false;
 }++cases;
 }std::printf("Windows focus/IME/idle message original differential passed: %zu cases\n",cases);
 return true;
 }
}
