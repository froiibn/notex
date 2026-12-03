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
namespace NotexWindowsCursorFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;}
HCURSOR NotexWindowsCursorSetCursor(HCURSOR p){NotexWindowsCursorFixtureState::call(0,reinterpret_cast<ptrdiff_t>(p),0);return nullptr;}
BOOL NotexWindowsCursorClientToScreen(HWND,POINT *p){NotexWindowsCursorFixtureState::call(1,p->x,p->y);p->x+=101;p->y+=205;return FALSE;}
BOOL NotexWindowsCursorScreenToClient(HWND,POINT *p){NotexWindowsCursorFixtureState::call(2,p->x,p->y);p->x-=101;p->y-=205;return FALSE;}
LRESULT NotexWindowsCursorDefWindowProc(HWND,UINT message,WPARAM w,LPARAM l){NotexWindowsCursorFixtureState::call(3,message,w);return l+17;}
BOOL NotexWindowsCursorSystemParametersInfo(UINT action,UINT,void *p,UINT){const auto value=NotexWindowsCursorFixtureState::call(4,action,0);if(value>=0)*static_cast<UINT *>(p)=static_cast<UINT>(value);return value!=-1;}
#define SetCursor NotexWindowsCursorSetCursor
#define ClientToScreen NotexWindowsCursorClientToScreen
#define ScreenToClient NotexWindowsCursorScreenToClient
#undef DefWindowProc
#define DefWindowProc NotexWindowsCursorDefWindowProc
#undef SystemParametersInfo
#define SystemParametersInfo NotexWindowsCursorSystemParametersInfo
namespace NotexWindowsCursorFixture{
namespace Sci{using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
using uptr_t=uintptr_t;using sptr_t=intptr_t;
struct Point{double x=0,y=0;};struct PRectangle{double left=0,top=0,right=0,bottom=0;};
POINT POINTFromLParam(LPARAM value){return {static_cast<short>(LOWORD(value)),static_cast<short>(HIWORD(value))};}Point PointFromPOINT(POINT p){return {double(p.x),double(p.y)};}Point PointFromLParam(LPARAM p){return PointFromPOINT(POINTFromLParam(p));}POINT POINTFromPoint(Point p){return {static_cast<LONG>(p.x),static_cast<LONG>(p.y)};}
struct Window{enum class Cursor{invalid,text,arrow,up,wait,horizontal,vertical,reverseArrow,hand};void SetCursor(Cursor c){NotexWindowsCursorFixtureState::call(5,static_cast<int>(c),0);}};
enum class CursorShape{Normal=-1,Arrow=2,Wait=4,ReverseArrow=7};enum class KeyMod{Norm=0,Shift=1,Ctrl=2,Alt=4};KeyMod ModifierFlags(bool s,bool c,bool a){return static_cast<KeyMod>(int(s)|(int(c)<<1)|(int(a)<<2));}
bool KeyboardIsKeyDown(int key){return NotexWindowsCursorFixtureState::call(6,key,0)!=0;}
bool BoundsContains(PRectangle bounds,HRGN region,PRectangle check){NotexWindowsCursorFixtureState::call(7,static_cast<int>(bounds.right),reinterpret_cast<ptrdiff_t>(region));return check.right<=bounds.right;}
struct ReverseCursor{HCURSOR Load(UINT dpi){return reinterpret_cast<HCURSOR>(NotexWindowsCursorFixtureState::call(8,dpi,0));}void Invalidate(){NotexWindowsCursorFixtureState::call(9,0,0);}};
struct Base{enum class DragDrop{none,initial,dragging};enum class PaintState{notPainting,painting,abandoned};CursorShape cursorMode=CursorShape::Normal;UINT dpi=144;float deviceScaleFactor=1.25f;ReverseCursor reverseArrowCursor;Window wMain;DragDrop inDragDrop=DragDrop::none;bool dragDropEnabled=true;ptrdiff_t hoverIndicatorPos=-1;PaintState paintState=PaintState::notPainting;PRectangle rcPaint{0,0,100,100};HRGN hRgnUpdate=nullptr;UINT linesPerScroll=7,charsPerScroll=9;BOOL typingWithoutCursor=FALSE;HWND MainHWND()const{return nullptr;}
 bool PointInSelMargin(Point p){return NotexWindowsCursorFixtureState::call(10,static_cast<int>(p.x),static_cast<int>(p.y))!=0;}Window::Cursor GetMarginCursor(Point p){NotexWindowsCursorFixtureState::call(11,static_cast<int>(p.x),static_cast<int>(p.y));return Window::Cursor::reverseArrow;}bool SelectionEmpty(){return NotexWindowsCursorFixtureState::call(12,0,0)!=0;}bool PointInSelection(Point p){return NotexWindowsCursorFixtureState::call(13,static_cast<int>(p.x),static_cast<int>(p.y))!=0;}bool PointIsHotspot(Point p){return NotexWindowsCursorFixtureState::call(14,static_cast<int>(p.x),static_cast<int>(p.y))!=0;}ptrdiff_t PositionFromLocation(Point p,bool a,bool b){NotexWindowsCursorFixtureState::call(15,a,b);return static_cast<int>(p.x);}Point PointMainCaret(){NotexWindowsCursorFixtureState::call(16,0,0);return {27.8,-13.7};}bool ShouldDisplayPopup(Point p){return NotexWindowsCursorFixtureState::call(17,static_cast<int>(p.x),static_cast<int>(p.y))!=0;}void ContextMenu(Point p){NotexWindowsCursorFixtureState::call(18,static_cast<int>(p.x),static_cast<int>(p.y));}};
#define DECLARE_CURSOR struct ScintillaWin:Base{void DisplayCursor(Window::Cursor);Window::Cursor ContextCursor(Point);sptr_t ShowContextMenu(unsigned int,uptr_t,sptr_t);void GetMouseParameters()noexcept;bool PaintContains(PRectangle);static KeyMod MouseModifiers(uptr_t)noexcept;};
namespace Original{DECLARE_CURSOR
#include "notex_reference_windows_cursor.inc"
}
namespace Port{DECLARE_CURSOR
#include "notex_windows_cursor_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::string error;std::vector<ptrdiff_t> fields;ptrdiff_t value=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields&&value==b.value;}};
template<class D>Result Run(int kind,int flags,int parameter,int mode,int action,int fault){D d;Result r;d.cursorMode=static_cast<CursorShape>(mode);d.dpi=flags&1?96:144;d.deviceScaleFactor=flags&2?1.0f:1.25f;d.inDragDrop=static_cast<typename D::DragDrop>((flags>>2)%3);d.dragDropEnabled=flags&16;d.hoverIndicatorPos=flags&32?17:-1;d.paintState=static_cast<typename D::PaintState>((flags>>6)%3);int count=0;
 NotexWindowsCursorFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(count++==fault&&kind!=3&&kind!=5)throw std::runtime_error("cursor operation");if(action==1&&op==10)d.dragDropEnabled=false;if(action==2&&op==14)d.hoverIndicatorPos=19;if(action==3&&op==8)d.cursorMode=CursorShape::Normal;if(op==4){if(a==SPI_GETWHEELSCROLLLINES)return action==4?ptrdiff_t(UINT_MAX):ptrdiff_t(action);if(a==SPI_GETWHEELSCROLLCHARS)return flags&256?-1:3;return 1;}if(op==6)return flags&512?1:0;if(op==8)return 77;if(op==10)return flags&1024?1:0;if(op==12)return flags&2048?1:0;if(op==13)return flags&256?1:0;if(op==14)return flags&512?1:0;if(op==17)return flags&1024?1:0;return 0;};
 try{switch(kind){case 0:d.DisplayCursor(static_cast<Window::Cursor>(parameter));break;case 1:r.value=static_cast<int>(d.ContextCursor({double(parameter),12.9}));break;case 2:r.value=d.ShowContextMenu(WM_CONTEXTMENU,uintptr_t(1)<<40,parameter==-1?sptr_t(-1):sptr_t(MAKELONG(parameter,parameter+8)));break;case 3:d.GetMouseParameters();break;case 4:r.value=d.PaintContains({0,0,double(parameter),10});break;case 5:r.value=static_cast<int>(d.MouseModifiers(static_cast<uptr_t>(parameter)));break;}}catch(const std::exception &e){r.error=e.what();}r.fields={d.linesPerScroll,d.charsPerScroll,d.typingWithoutCursor,static_cast<int>(d.cursorMode)};return r;}
extern "C" bool notex_compare_windows_cursor_reference(){size_t cases=0;for(int kind=0;kind<6;++kind)for(int flags=0;flags<4096;flags+=31)for(int parameter:{-1,0,1,2,3,7,8,101})for(int mode:{-1,2,4,7})for(int action=0;action<5;++action)for(int fault=-1;fault<7;++fault){if(!(Run<Original::ScintillaWin>(kind,flags,parameter,mode,action,fault)==Run<Port::ScintillaWin>(kind,flags,parameter,mode,action,fault))){std::fprintf(stderr,"cursor mismatch %d %d %d %d %d %d\n",kind,flags,parameter,mode,action,fault);return false;}++cases;}std::printf("Windows cursor/menu/mouse configuration original differential passed: %zu cases\n",cases);return true;}
}
