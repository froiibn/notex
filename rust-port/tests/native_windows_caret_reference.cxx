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
#include <utility>
#include <vector>
namespace NotexWindowsCaretFixtureState{using Event=std::tuple<int,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t>;std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t)> call;}
HBITMAP NotexWindowsCaretCreateBitmap(int w,int h,UINT planes,UINT bits,const void *data){using namespace NotexWindowsCaretFixtureState;const int size=(((w+15)&~15)>>3)*h;if(size>0){const auto *bytes=static_cast<const BYTE *>(data);for(int i=0;i<size;++i)if(bytes[i]!=0)throw std::runtime_error("nonzero bitmap");}return reinterpret_cast<HBITMAP>(call(0,w,h,planes,bits));}
BOOL NotexWindowsCaretCreateCaret(HWND,HBITMAP bitmap,int w,int h){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(1,reinterpret_cast<ptrdiff_t>(bitmap),w,h,0));}
BOOL NotexWindowsCaretHideCaret(HWND){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(2,0,0,0,0));}
BOOL NotexWindowsCaretDestroyCaret(){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(3,0,0,0,0));}
BOOL NotexWindowsCaretDeleteObject(HGDIOBJ p){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(4,reinterpret_cast<ptrdiff_t>(p),0,0,0));}
BOOL NotexWindowsCaretShowCaret(HWND){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(5,0,0,0,0));}
BOOL NotexWindowsCaretSetCaretPos(int x,int y){return static_cast<BOOL>(NotexWindowsCaretFixtureState::call(6,x,y,0,0));}
#define CreateBitmap NotexWindowsCaretCreateBitmap
#define CreateCaret NotexWindowsCaretCreateCaret
#define DestroyCaret NotexWindowsCaretDestroyCaret
#define HideCaret NotexWindowsCaretHideCaret
#define ShowCaret NotexWindowsCaretShowCaret
#define SetCaretPos NotexWindowsCaretSetCaretPos
#define DeleteObject NotexWindowsCaretDeleteObject
namespace NotexWindowsCaretFixture{
namespace Sci{using Line=ptrdiff_t;}
struct Point{double x,y;};enum class Technology{Default,DirectWrite};
struct Doc{bool tentative=false;bool TentativeActive()const{NotexWindowsCaretFixtureState::call(7,0,0,0,0);return tentative;}};
struct ViewStyle{struct{int width=1;}caret;int lineHeight=17;};
struct Base{ViewStyle vs;int sysCaretWidth=2,sysCaretHeight=18;HBITMAP sysCaretBitmap=nullptr;bool hasFocus=false;Technology technology=Technology::Default;Doc document;Doc *pdoc=&document;Point point{2.7,-3.9};HWND MainHWND()const{return nullptr;}Point PointMainCaret()const{NotexWindowsCaretFixtureState::call(8,0,0,0,0);return point;}void Redraw(){NotexWindowsCaretFixtureState::call(9,0,0,0,0);}};
#define DECLARE_CARET struct ScintillaWin:Base{bool HasCaretSizeChanged()const noexcept;BOOL CreateSystemCaret();BOOL DestroySystemCaret()noexcept;void UpdateSystemCaret();void ScrollText(Sci::Line);};
namespace Original{DECLARE_CARET
#include "notex_reference_windows_caret.inc"
}
namespace Port{DECLARE_CARET
#include "notex_windows_caret_adapter.inc"
}
struct Result{std::vector<NotexWindowsCaretFixtureState::Event> events;std::string error;std::vector<ptrdiff_t> fields;int result=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields&&result==b.result;}};
template<class D>Result Run(int kind,int flags,int width,int height,int action,int fault){D d;Result r;d.vs.caret.width=width;d.vs.lineHeight=height;d.sysCaretWidth=flags&1?width:3;d.sysCaretHeight=flags&2?height:21;d.sysCaretBitmap=reinterpret_cast<HBITMAP>(size_t(flags&4?47:0));d.hasFocus=flags&8;d.document.tentative=flags&16;d.technology=flags&32?Technology::DirectWrite:Technology::Default;int count=0;
 NotexWindowsCaretFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t c,ptrdiff_t e)->ptrdiff_t{r.events.emplace_back(op,a,b,c,e);if(count++==fault&&kind!=0&&kind!=2&&(op==0||op==1||op>=5))throw std::runtime_error("caret operation");if(action==1&&op==0){d.sysCaretWidth=13;d.sysCaretHeight=29;}if(action==2&&op==1)d.technology=Technology::DirectWrite;if(action==3&&op==3)d.sysCaretBitmap=nullptr;if(action==4&&op==7)d.vs.caret.width=4;if(action==5&&op==8)d.point={-17.9,38.2};if(op==0)return flags&64?71:0;if(op==1||op==3)return flags&64?-1:0;return 0;};
 try{switch(kind){case 0:r.result=d.HasCaretSizeChanged();break;case 1:r.result=d.CreateSystemCaret();break;case 2:r.result=d.DestroySystemCaret();break;case 3:d.UpdateSystemCaret();break;case 4:d.ScrollText(900);break;}}catch(const std::exception &e){r.error=e.what();}r.fields={d.sysCaretWidth,d.sysCaretHeight,reinterpret_cast<ptrdiff_t>(d.sysCaretBitmap),static_cast<int>(d.technology)};return r;}
extern "C" bool notex_compare_windows_caret_reference(){size_t cases=0;for(int kind=0;kind<5;++kind)for(int flags=0;flags<128;++flags)for(int width:{-17,-1,0,1,2,16,17})for(int height:{-1,0,1,17})for(int action=0;action<6;++action)for(int fault=-1;fault<10;++fault){if(!(Run<Original::ScintillaWin>(kind,flags,width,height,action,fault)==Run<Port::ScintillaWin>(kind,flags,width,height,action,fault))){std::fprintf(stderr,"caret mismatch %d %d %d %d %d %d\n",kind,flags,width,height,action,fault);return false;}++cases;}std::printf("Windows system caret original differential passed: %zu cases\n",cases);return true;}
}
