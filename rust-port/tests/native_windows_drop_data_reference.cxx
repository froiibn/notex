#define NOMINMAX
#include <windows.h>
#include <ole2.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
namespace NotexWindowsDropDataFixtureState {struct Data {std::function<HRESULT(FORMATETC *,STGMEDIUM *)> get;std::function<HRESULT(FORMATETC *)> query;HRESULT GetData(FORMATETC *format,STGMEDIUM *medium){return get(format,medium);}HRESULT QueryGetData(FORMATETC *format){return query(format);}};std::function<void(int,int64_t,int64_t)> event;bool lock=true;std::function<BOOL()> clipboard;std::function<void(DWORD)> sleep;}
void NotexWindowsDropDataFixtureTestReleaseStgMedium(STGMEDIUM *m){NotexWindowsDropDataFixtureState::event(8,reinterpret_cast<intptr_t>(m->hGlobal),0);m->hGlobal=nullptr;}
BOOL NotexWindowsDropDataFixtureTestScreenToClient(HWND,POINT *point){NotexWindowsDropDataFixtureState::event(9,point->x,point->y);point->x+=10;point->y+=20;return TRUE;}
BOOL NotexWindowsDropDataFixtureTestOpenClipboard(HWND){return NotexWindowsDropDataFixtureState::clipboard();}void NotexWindowsDropDataFixtureTestSleep(DWORD ms){NotexWindowsDropDataFixtureState::sleep(ms);}
#define ReleaseStgMedium NotexWindowsDropDataFixtureTestReleaseStgMedium
#define ScreenToClient NotexWindowsDropDataFixtureTestScreenToClient
#define OpenClipboard NotexWindowsDropDataFixtureTestOpenClipboard
#define Sleep NotexWindowsDropDataFixtureTestSleep
extern "C" void notex_windows_format_fill(FORMATETC *,CLIPFORMAT)noexcept;
extern "C" int notex_windows_drag_failure_status()noexcept;
namespace Sci {using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
namespace {
using LPDATAOBJECT=NotexWindowsDropDataFixtureState::Data *;
enum class Status{Ok=0,Failure=1};
struct Point{double x,y;};Point PointFromPOINT(POINT p){return {static_cast<double>(p.x),static_cast<double>(p.y)};}
struct SelectionPosition{Sci::Position position=-1;SelectionPosition()=default;explicit SelectionPosition(Sci::Position p):position(p){}};
struct SelectionText{};
class GlobalMemory {HGLOBAL hand=nullptr;public:void *ptr=nullptr;GlobalMemory()noexcept=default;explicit GlobalMemory(HGLOBAL h)noexcept:hand(h){NotexWindowsDropDataFixtureState::event(5,reinterpret_cast<intptr_t>(h),0);static wchar_t text[]=L"text";ptr=NotexWindowsDropDataFixtureState::lock?text:nullptr;}void Assign(HGLOBAL h){hand=h;ptr=NotexWindowsDropDataFixtureState::lock?reinterpret_cast<void *>(0x77):nullptr;}HGLOBAL Unlock()noexcept{NotexWindowsDropDataFixtureState::event(7,reinterpret_cast<intptr_t>(hand),0);auto result=hand;hand=nullptr;ptr=nullptr;return result;}explicit operator bool()const noexcept{return ptr!=nullptr;}};
bool SupportedFormat(const FORMATETC *f)noexcept{return f->cfFormat==13&&f->ptd==nullptr&&(f->dwAspect&1)&&f->lindex==-1&&(f->tymed&1);}
using Event=std::tuple<int,int64_t,int64_t,int>;
struct Base {bool dragDropEnabled=true,empty=false,allocate=true;Status errorStatus=Status::Ok;CLIPFORMAT cfColumnSelect=44;SelectionText drag;Sci::Position dragPosition=77;
	DWORD EffectFromState(DWORD keys)const{NotexWindowsDropDataFixtureState::event(0,keys,0);return keys&MK_CONTROL?1:2;}void SetDragPosition(SelectionPosition p){NotexWindowsDropDataFixtureState::event(1,p.position,0);dragPosition=p.position;}std::string EncodeWString(std::wstring_view text){NotexWindowsDropDataFixtureState::event(6,text.size(),0);return empty?std::string():std::string("utf8");}HWND MainHWND()const noexcept{return reinterpret_cast<HWND>(0x123);}bool UserVirtualSpace()const noexcept{return true;}SelectionPosition SPositionFromLocation(Point p,bool,bool,bool){NotexWindowsDropDataFixtureState::event(10,static_cast<int64_t>(p.x),static_cast<int64_t>(p.y));return SelectionPosition(static_cast<Sci::Position>(p.x+p.y*100));}void DropAt(SelectionPosition p,const std::string &s,bool moving,bool rectangular){NotexWindowsDropDataFixtureState::event(11,p.position,s.size());NotexWindowsDropDataFixtureState::event(12,moving,rectangular);}void CopyToGlobal(GlobalMemory &memory,const SelectionText &){NotexWindowsDropDataFixtureState::event(13,0,0);if(allocate)memory.Assign(reinterpret_cast<HGLOBAL>(0x99));}
};
#define DECLARE_WINDOW struct ScintillaWin:Base {HRESULT STDMETHODCALLTYPE Drop(LPDATAOBJECT,DWORD,POINTL,PDWORD);HRESULT STDMETHODCALLTYPE GetData(FORMATETC *,STGMEDIUM *);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_drop_data.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_drop_data_adapter.inc"
}
struct Result{std::vector<Event> events;std::string error;std::vector<int64_t> fields;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields;}};
template<class D>Result Run(int mode,int flags,HRESULT getResult,HRESULT queryResult,int failure){D d;NotexWindowsDropDataFixtureState::Data source;Result r;int count=0;d.dragDropEnabled=flags&1;d.empty=flags&2;d.allocate=flags&4;NotexWindowsDropDataFixtureState::lock=flags&8;DWORD effect=77;
	NotexWindowsDropDataFixtureState::event=[&](int op,int64_t a,int64_t b){r.events.emplace_back(op,a,b,static_cast<int>(d.errorStatus));const bool canThrow=op!=5&&op!=7;if(count++==failure&&canThrow)throw std::runtime_error("operation");if(flags&16&&op==4)effect=1;};
	source.get=[&](FORMATETC *format,STGMEDIUM *medium){NotexWindowsDropDataFixtureState::event(3,format->cfFormat,format->tymed);medium->hGlobal=flags&4?reinterpret_cast<HGLOBAL>(0x99):nullptr;return getResult;};source.query=[&](FORMATETC *format){NotexWindowsDropDataFixtureState::event(4,format->cfFormat,format->tymed);return queryResult;};
	FORMATETC input={flags&32?CLIPFORMAT(44):CLIPFORMAT(13),nullptr,1,-1,1};STGMEDIUM output{};output.tymed=88;output.hGlobal=reinterpret_cast<HGLOBAL>(0x55);output.pUnkForRelease=reinterpret_cast<IUnknown *>(0x66);HRESULT result=-77;
	try{if(mode==0)result=d.Drop(flags&64?nullptr:&source,flags&128?MK_CONTROL:0,{3,5},&effect);else result=d.GetData(&input,&output);}catch(const std::exception &e){r.error=e.what();}
	r.fields={result,effect,static_cast<int>(d.errorStatus),d.dragPosition,output.tymed,reinterpret_cast<intptr_t>(output.hGlobal),reinterpret_cast<intptr_t>(output.pUnkForRelease)};NotexWindowsDropDataFixtureState::event={};return r;
}
}
extern "C" bool notex_compare_windows_drop_data_reference(){size_t cases=0;for(int mode=0;mode<2;++mode)for(int flags=0;flags<256;++flags)for(HRESULT get:{S_OK,S_FALSE,E_FAIL})for(HRESULT query:{S_OK,S_FALSE,E_FAIL})for(int failure=-1;failure<15;++failure){if(!(Run<Original::ScintillaWin>(mode,flags,get,query,failure)==Run<Port::ScintillaWin>(mode,flags,get,query,failure))){std::fprintf(stderr,"drop data mismatch %d %d %ld %ld %d\n",mode,flags,get,query,failure);return false;}++cases;}
	for(int success=0;success<256;++success){std::vector<int64_t> first,second;int tries=0;NotexWindowsDropDataFixtureState::clipboard=[&](){first.push_back(-1);return success&(1<<tries++)?TRUE:FALSE;};NotexWindowsDropDataFixtureState::sleep=[&](DWORD ms){first.push_back(ms);};const bool a=Original::OpenClipboardRetry(nullptr);tries=0;NotexWindowsDropDataFixtureState::clipboard=[&](){second.push_back(-1);return success&(1<<tries++)?TRUE:FALSE;};NotexWindowsDropDataFixtureState::sleep=[&](DWORD ms){second.push_back(ms);};const bool b=Port::OpenClipboardRetry(nullptr);if(a!=b||first!=second)return false;++cases;}NotexWindowsDropDataFixtureState::clipboard={};NotexWindowsDropDataFixtureState::sleep={};std::printf("Windows drop/data/retry original differential passed: %zu cases\n",cases);return true;
}
