#define NOMINMAX
#include <windows.h>
#include <ole2.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsDragFixtureState {struct Data {std::function<HRESULT(FORMATETC *)> query;HRESULT QueryGetData(FORMATETC *format){return query(format);}};struct Source{};std::function<HRESULT(DWORD,DWORD *)> drag;std::function<BOOL(POINT *)> screen;}
HRESULT NotexWindowsDragFixtureTestDoDragDrop(NotexWindowsDragFixtureState::Data *,NotexWindowsDragFixtureState::Source *,DWORD allowed,DWORD *effect){return NotexWindowsDragFixtureState::drag(allowed,effect);}
BOOL NotexWindowsDragFixtureTestScreenToClient(HWND,POINT *point){return NotexWindowsDragFixtureState::screen(point);}
#define DoDragDrop NotexWindowsDragFixtureTestDoDragDrop
#define ScreenToClient NotexWindowsDragFixtureTestScreenToClient
namespace Sci {using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
namespace {
using IDataObject=NotexWindowsDragFixtureState::Data;using IDropSource=NotexWindowsDragFixtureState::Source;using LPDATAOBJECT=NotexWindowsDragFixtureState::Data *;
enum class DragDrop {none,dragging};enum class Status {Ok=0,Failure=1};
struct Point {double x,y;};Point PointFromPOINT(POINT p){return {static_cast<double>(p.x),static_cast<double>(p.y)};}
struct SelectionPosition {Sci::Position position=-1;SelectionPosition()=default;explicit SelectionPosition(Sci::Position p):position(p){}};
struct Doc {bool readonly=false;bool IsReadOnly()const noexcept{return readonly;}};
using Event=std::tuple<int,int64_t,int64_t,int64_t>;
struct Base {NotexWindowsDragFixtureState::Data dob;NotexWindowsDragFixtureState::Source ds;Doc document;Doc *pdoc=&document;DragDrop inDragDrop=DragDrop::none;Status errorStatus=Status::Ok;bool dropWentOutside=false,dragDropEnabled=true,hasOKText=true;Sci::Position dragPosition=99;std::function<void(int,int64_t,int64_t)> event;
	void ClearSelection(){event(1,0,0);}void SetDragPosition(SelectionPosition position){event(2,position.position,0);dragPosition=position.position;}DWORD EffectFromState(DWORD keys)const{event(3,keys,0);return keys&MK_CONTROL?DROPEFFECT_COPY:(inDragDrop==DragDrop::dragging?DROPEFFECT_MOVE:DROPEFFECT_COPY);}HWND MainHWND()const noexcept{return reinterpret_cast<HWND>(0x123);}bool UserVirtualSpace()const noexcept{return true;}SelectionPosition SPositionFromLocation(Point point,bool,bool,bool){event(4,static_cast<int64_t>(point.x),static_cast<int64_t>(point.y));return SelectionPosition(static_cast<Sci::Position>(point.x+point.y*100));}
};
#define DECLARE_WINDOW struct ScintillaWin:Base {void StartDrag();HRESULT STDMETHODCALLTYPE DragEnter(LPDATAOBJECT,DWORD,POINTL,PDWORD);HRESULT STDMETHODCALLTYPE DragOver(DWORD,POINTL,PDWORD);HRESULT STDMETHODCALLTYPE DragLeave();};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_drag.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_drag_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::vector<int64_t> state;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&state==b.state;}};
template<class D>Result Run(int mode,int flags,HRESULT osResult,DWORD effect,int action,int failure){D d;Result r;int count=0;d.dragDropEnabled=flags&1;d.hasOKText=flags&2;d.document.readonly=flags&4;d.inDragDrop=flags&8?DragDrop::dragging:DragDrop::none;d.dropWentOutside=flags&16;
	d.event=[&](int op,int64_t a,int64_t b){r.events.emplace_back(op,a,b,static_cast<int>(d.inDragDrop));if(count++==failure)throw std::runtime_error("operation");};
	NotexWindowsDragFixtureState::drag=[&](DWORD allowed,DWORD *output){d.event(5,allowed,0);*output=effect;if(action==1)d.dropWentOutside=false;if(action==2)d.dropWentOutside=true;return osResult;};
	NotexWindowsDragFixtureState::screen=[&](POINT *p){d.event(6,p->x,p->y);p->x+=10;p->y+=20;return TRUE;};
	d.dob.query=[&](FORMATETC *format){d.event(7,format->cfFormat,format->tymed);if(action==3)d.hasOKText=false;return osResult;};
	DWORD chosen=77;HRESULT result=-77;try{switch(mode){case 0:d.StartDrag();break;case 1:result=d.DragEnter(flags&32?nullptr:&d.dob,flags&64?MK_CONTROL:0,{3,5},&chosen);break;case 2:result=d.DragOver(flags&64?MK_CONTROL:0,{3,5},&chosen);break;case 3:result=d.DragLeave();break;}}
	catch(const std::exception &e){r.error=e.what();}r.state={result,chosen,static_cast<int>(d.inDragDrop),static_cast<int>(d.errorStatus),d.dropWentOutside,d.hasOKText,d.dragPosition};NotexWindowsDragFixtureState::drag={};NotexWindowsDragFixtureState::screen={};return r;
}
}
extern "C" bool notex_compare_windows_drag_reference(){size_t cases=0;for(int mode=0;mode<4;++mode)for(int flags=0;flags<128;++flags)for(HRESULT status:{S_OK,S_FALSE,DRAGDROP_S_DROP,DRAGDROP_S_CANCEL,E_FAIL})for(DWORD effect:{DWORD(0),DWORD(1),DWORD(2),DWORD(3)})for(int action=0;action<4;++action)for(int failure=-1;failure<7;++failure){if(!(Run<Original::ScintillaWin>(mode,flags,status,effect,action,failure)==Run<Port::ScintillaWin>(mode,flags,status,effect,action,failure))){std::fprintf(stderr,"Windows drag mismatch %d %d %ld %lu %d %d\n",mode,flags,status,effect,action,failure);return false;}++cases;}std::printf("Windows drag lifecycle original differential passed: %zu cases\n",cases);return true;}
