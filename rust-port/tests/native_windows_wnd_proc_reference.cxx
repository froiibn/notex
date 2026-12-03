#define NOMINMAX
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <richedit.h>
#include <imm.h>
#include <ole2.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <new>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/include/ScintillaMessages.h"
namespace NotexWindowsWndProcFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;}
int NotexWindowsWndProcCtrlID(HWND){return static_cast<int>(NotexWindowsWndProcFixtureState::call(0,0,0));}
HRESULT NotexWindowsWndProcRegister(HWND,void *){NotexWindowsWndProcFixtureState::call(1,0,0);return E_FAIL;}
LRESULT NotexWindowsWndProcDef(HWND,UINT msg,WPARAM w,LPARAM l){NotexWindowsWndProcFixtureState::call(2,msg,w);return l^0x1234;}
LRESULT NotexWindowsWndProcSend(HWND,UINT msg,WPARAM w,LPARAM l){NotexWindowsWndProcFixtureState::call(3,msg,w);return l;}
BOOL NotexWindowsWndProcCursor(POINT *p){const auto okay=NotexWindowsWndProcFixtureState::call(4,0,0);if(okay)*p={27,39};return static_cast<BOOL>(okay);}
BOOL NotexWindowsWndProcScreen(HWND,POINT *p){NotexWindowsWndProcFixtureState::call(5,p->x,p->y);p->x-=11;p->y-=23;return FALSE;}
#define GetDlgCtrlID NotexWindowsWndProcCtrlID
#define RegisterDragDrop NotexWindowsWndProcRegister
#undef DefWindowProc
#define DefWindowProc NotexWindowsWndProcDef
#undef SendMessage
#define SendMessage NotexWindowsWndProcSend
#define GetCursorPos NotexWindowsWndProcCursor
#define ScreenToClient NotexWindowsWndProcScreen
namespace NotexWindowsWndProcFixture{
using Scintilla::Status;using Scintilla::Message;using Scintilla::Technology;using uptr_t=uintptr_t;using sptr_t=intptr_t;
struct Failure{Status status;};
constexpr unsigned int SC_WIN_IDLE=5001,SC_WORK_IDLE=5002;
struct Window{HWND GetID()const{return reinterpret_cast<HWND>(17);}};HWND HwndFromWindow(Window){NotexWindowsWndProcFixtureState::call(6,0,0);return nullptr;}
UINT DpiForWindow(HWND){return static_cast<UINT>(NotexWindowsWndProcFixtureState::call(7,0,0));}
struct Point{double x,y;};Point PointFromPOINT(POINT p){return {double(p.x),double(p.y)};}
Message SciMessageFromEM(unsigned int msg){NotexWindowsWndProcFixtureState::call(8,msg,0);return static_cast<Message>(msg==0x555?2184:msg);}
struct ScintillaBase{sptr_t WndProc(Message msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(9,static_cast<int>(msg),w);return l^0x76543210;}};
struct ReverseCursor{void Invalidate(){NotexWindowsWndProcFixtureState::call(10,0,0);}};
struct Base:ScintillaBase{enum{idleTimerID=2,fineTimerStart=3};enum class TickReason{caret,scroll,widen,dwell,platform};Window wMain;int dt=0,ctrlID=-1;struct{bool state=false;}idler;bool cursorIsHidden=false,capturedMouse=true;Technology technology=Technology::Default;UINT dpi=144;Status errorStatus=static_cast<Status>(41);ReverseCursor reverseArrowCursor;HWND MainHWND()const{return nullptr;}
 void UpdateBaseElements(){NotexWindowsWndProcFixtureState::call(11,0,0);}void GetMouseParameters(){NotexWindowsWndProcFixtureState::call(12,0,0);}void Command(int cmd){NotexWindowsWndProcFixtureState::call(13,cmd,0);}sptr_t WndPaint(){return NotexWindowsWndProcFixtureState::call(14,0,0);}bool IsCompatibleDC(HDC dc){return NotexWindowsWndProcFixtureState::call(15,reinterpret_cast<ptrdiff_t>(dc),0)!=0;}void FullPaintDC(HDC dc){NotexWindowsWndProcFixtureState::call(16,reinterpret_cast<ptrdiff_t>(dc),0);}void ScrollMessage(uptr_t w){NotexWindowsWndProcFixtureState::call(17,w,0);}void HorizontalScrollMessage(uptr_t w){NotexWindowsWndProcFixtureState::call(18,w,0);}void SizeWindow(){NotexWindowsWndProcFixtureState::call(19,0,0);}void TickFor(TickReason r){NotexWindowsWndProcFixtureState::call(20,static_cast<int>(r),0);}sptr_t IdleMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(21,msg,w);return l^21;}sptr_t MouseMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(22,msg,w);return l^22;}int ContextCursor(Point p){NotexWindowsWndProcFixtureState::call(23,static_cast<int>(p.x),static_cast<int>(p.y));return 7;}void DisplayCursor(int c){NotexWindowsWndProcFixtureState::call(24,c,0);}sptr_t KeyMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(25,msg,w);return l^25;}bool UpdateRenderingParams(bool force){return NotexWindowsWndProcFixtureState::call(26,force,0)!=0;}void InvalidateStyleRedraw(){NotexWindowsWndProcFixtureState::call(27,0,0);}sptr_t FocusMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(28,msg,w);return l^28;}void InvalidateStyleData(){NotexWindowsWndProcFixtureState::call(29,0,0);}sptr_t ShowContextMenu(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(30,msg,w);return l^30;}void SetScrollBars(){NotexWindowsWndProcFixtureState::call(31,0,0);}void SetVerticalScrollPos(){NotexWindowsWndProcFixtureState::call(32,0,0);}void SetHorizontalScrollPos(){NotexWindowsWndProcFixtureState::call(33,0,0);}void DropGraphics(){NotexWindowsWndProcFixtureState::call(34,0,0);}void Redraw(){NotexWindowsWndProcFixtureState::call(35,0,0);}sptr_t GetTextLength(){return NotexWindowsWndProcFixtureState::call(36,0,0);}sptr_t GetText(uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(37,w,l);return 37;}sptr_t IMEMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(38,msg,w);return l^38;}sptr_t EditMessage(UINT msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(39,msg,w);return l^39;}sptr_t SciMessage(Message msg,uptr_t w,sptr_t l){NotexWindowsWndProcFixtureState::call(40,static_cast<int>(msg),w);return l^40;}
};
#define DECLARE_WND struct ScintillaWin:Base{sptr_t WndProc(Message,uptr_t,sptr_t);};
namespace Original{DECLARE_WND
#include "notex_reference_windows_wnd_proc.inc"
}
namespace Port{DECLARE_WND
#include "notex_windows_wnd_proc_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::vector<ptrdiff_t> fields;sptr_t result=0;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&result==b.result;}};
template<class D>Result Run(UINT msg,uptr_t w,sptr_t l,int flags,int fault,int exception){D d;Result r;d.idler.state=flags&1;d.cursorIsHidden=flags&2;d.technology=flags&4?Technology::DirectWrite:Technology::Default;int count=0;
 NotexWindowsWndProcFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(count++==fault){if(exception==0)throw std::bad_alloc();if(exception==1)throw Failure{static_cast<Status>(73)};throw std::runtime_error("window operation");}if(op==0)return 31;if(op==4)return flags&8?1:0;if(op==7){if(flags&16)d.dpi=192;return 192;}if(op==15)return flags&8?1:0;if(op==26)return flags&8?1:0;return op+0x100000000LL;};
 r.result=d.WndProc(static_cast<Message>(msg),w,l);r.fields={d.ctrlID,d.dpi,d.capturedMouse,static_cast<int>(d.errorStatus),static_cast<int>(d.technology)};return r;}
extern "C" bool notex_compare_windows_wnd_proc_reference(){size_t cases=0;const std::vector<UINT> messages={0,WM_CREATE,WM_COMMAND,WM_PAINT,WM_PRINTCLIENT,WM_VSCROLL,WM_HSCROLL,WM_SIZE,WM_TIMER,SC_WIN_IDLE,SC_WORK_IDLE,WM_GETMINMAXINFO,WM_LBUTTONDOWN,WM_LBUTTONUP,WM_RBUTTONDOWN,WM_MBUTTONDOWN,WM_MOUSEMOVE,WM_MOUSELEAVE,WM_MOUSEWHEEL,WM_MOUSEHWHEEL,WM_SETCURSOR,WM_SYSKEYDOWN,WM_KEYDOWN,WM_KEYUP,WM_CHAR,WM_UNICHAR,WM_SETTINGCHANGE,WM_GETDLGCODE,WM_KILLFOCUS,WM_SETFOCUS,WM_SYSCOLORCHANGE,WM_DPICHANGED,WM_DPICHANGED_AFTERPARENT,WM_CONTEXTMENU,WM_ERASEBKGND,WM_SETREDRAW,WM_CAPTURECHANGED,WM_MOVE,WM_MOUSEACTIVATE,WM_NCHITTEST,WM_NCCALCSIZE,WM_NCMOUSEMOVE,WM_NCLBUTTONDOWN,WM_SYSCOMMAND,WM_WINDOWPOSCHANGING,WM_NCPAINT,WM_WINDOWPOSCHANGED,WM_GETTEXTLENGTH,WM_GETTEXT,WM_INPUTLANGCHANGE,WM_INPUTLANGCHANGEREQUEST,WM_IME_KEYDOWN,WM_IME_REQUEST,WM_IME_STARTCOMPOSITION,WM_IME_ENDCOMPOSITION,WM_IME_COMPOSITION,WM_IME_SETCONTEXT,WM_IME_NOTIFY,EM_LINEFROMCHAR,EM_EXLINEFROMCHAR,EM_GETSEL,EM_EXGETSEL,EM_SETSEL,EM_EXSETSEL,2184,2772,2185,5000,2400,2630,2709,2447,2449,0x555,0xffffffff};
 for(UINT msg:messages)for(uptr_t w:{uptr_t(0),uptr_t(2),uptr_t(0xabcdef01),uptr_t(1)<<35})for(sptr_t l:{sptr_t(0),sptr_t(1),sptr_t(0x10001),sptr_t(-1)})for(int flags=0;flags<32;flags+=3)for(int fault=-1;fault<9;++fault)for(int exception=0;exception<3;++exception){if(!(Run<Original::ScintillaWin>(msg,w,l,flags,fault,exception)==Run<Port::ScintillaWin>(msg,w,l,flags,fault,exception))){std::fprintf(stderr,"Windows WndProc mismatch msg=%x w=%llu l=%lld flags=%d fault=%d exception=%d\n",msg,(unsigned long long)w,(long long)l,flags,fault,exception);return false;}++cases;}
 for(UINT msg=0;msg<65536;++msg){if(!(Run<Original::ScintillaWin>(msg,0,0,0,-1,0)==Run<Port::ScintillaWin>(msg,0,0,0,-1,0)))return false;++cases;}
 std::printf("Windows WndProc original dispatch differential passed: %zu cases\n",cases);return true;}
}

