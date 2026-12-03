#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <limits>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "Geometry.h"
#include "notex_listbox_geometry_ffi.h"
using Scintilla::Internal::PRectangle;using Scintilla::Internal::Point;
using WPARAM=uintptr_t;using LPARAM=intptr_t;using LRESULT=intptr_t;using LONG=int32_t;
struct POINT{LONG x,y;};
namespace NotexListboxGeometryReference{struct Model;}
using HWND=NotexListboxGeometryReference::Model*;
void GetCursorPos(POINT*);void SetCapture(HWND);LRESULT DefWindowProc(HWND,unsigned int,WPARAM,LPARAM);
constexpr int HTLEFT=10,HTRIGHT=11,HTTOP=12,HTTOPLEFT=13,HTTOPRIGHT=14,HTBOTTOM=15,HTBOTTOMLEFT=16,HTBOTTOMRIGHT=17,HTERROR=-2;
constexpr unsigned int WM_NCHITTEST=0x84;constexpr int SM_CXVSCROLL=2,SM_CYMINTRACK=35;
#define GET_Y_LPARAM(lParam) static_cast<int>(static_cast<int16_t>((static_cast<uintptr_t>(lParam)>>16)&0xffff))
Point PointFromPOINT(POINT p){return Point::FromInts(p.x,p.y);}
namespace NotexListboxGeometryReference{
constexpr int commonItemLength=12;
struct ImageSet{int width=0,height=0;int GetWidth()const{return width;}int GetHeight()const{return height;}};
struct Storage{int count=0;int Count()const{return count;}};
struct Model{ImageSet images;Storage lti;int lineHeight=10,maxItemCharacters=0,seed=0,top=0,throwAt=-1;unsigned int aveCharWidth=8,maxCharWidth=1,dpi=96;WPARAM resizeHit=0;PRectangle position,rcPreSize;Point dragOffset,location;HWND lb=this;int nativeHit=12;POINT cursor{},extent{};std::vector<std::tuple<int,int,int>>events;
static constexpr POINT ItemInset{0,0},TextInset{2,0},ImageInset{1,0};
void Hit(int op,int a=0,int b=0){events.emplace_back(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("geometry fault");}
PRectangle GetPosition(){Hit(0);return position;}PRectangle GetPosition()const{return const_cast<Model*>(this)->GetPosition();}
void SetPosition(PRectangle r){Hit(18);position=r;}
HWND GetHWND()const noexcept{return const_cast<Model*>(this);}
void AdjustWindowRect(PRectangle*r,unsigned int d)const noexcept{auto&e=*const_cast<Model*>(this);e.events.emplace_back(12,d,0);r->left-=d/48;r->right+=d/48;r->top-=d/32;r->bottom+=d/32;}
POINT GetClientExtent()const noexcept{auto&e=*const_cast<Model*>(this);e.events.emplace_back(25,0,0);return extent;}
int Length(){Hit(26);return lti.count;}
};
Model*active=nullptr;
int SystemMetricsForDpi(int kind,unsigned int d){active->events.emplace_back(kind==SM_CXVSCROLL?8:23,d,0);if(active->seed%7==0)active->aveCharWidth+=2;return kind==SM_CXVSCROLL?17:39;}
int ListBox_GetTopIndex(Model*e){e->Hit(27);return e->top;}
void ListBox_SetTopIndex(Model*e,intptr_t n){e->Hit(28,static_cast<int>(n));e->top=static_cast<int>(n);}
struct Original:Model{int TextOffset()const noexcept;int ItemHeight()const noexcept;int MinClientWidth()const noexcept;POINT MinTrackSize()const noexcept;POINT MaxTrackSize()const noexcept;int CaretFromEdge();void ResizeToCursor();void StartResize(WPARAM);LRESULT NcHitTest(WPARAM,LPARAM)const;void CentreItem(int);};
struct Owned:Model{int TextOffset()const noexcept;int ItemHeight()const noexcept;int MinClientWidth()const noexcept;POINT MinTrackSize()const noexcept;POINT MaxTrackSize()const noexcept;int CaretFromEdge();void ResizeToCursor();void StartResize(WPARAM);LRESULT NcHitTest(WPARAM,LPARAM)const;void CentreItem(int);};
#define ListBoxX Original
#include "notex_reference_listbox_geometry_offset.inc"
#include "notex_reference_listbox_geometry_height.inc"
#include "notex_reference_listbox_geometry_width.inc"
#include "notex_reference_listbox_geometry_min.inc"
#include "notex_reference_listbox_geometry_max.inc"
#include "notex_reference_listbox_geometry_caret.inc"
#include "notex_reference_listbox_geometry_resize.inc"
#include "notex_reference_listbox_geometry_start.inc"
#include "notex_reference_listbox_geometry_hit.inc"
#include "notex_reference_listbox_geometry_centre.inc"
#undef ListBoxX
#define ListBoxX Owned
int ListBoxX::TextOffset()const noexcept{
#include "notex_listbox_geometry_offset_body.inc"
}
int ListBoxX::ItemHeight()const noexcept{
#include "notex_listbox_geometry_height_body.inc"
}
int ListBoxX::MinClientWidth()const noexcept{
#include "notex_listbox_geometry_width_body.inc"
}
POINT ListBoxX::MinTrackSize()const noexcept{
#include "notex_listbox_geometry_min_body.inc"
}
POINT ListBoxX::MaxTrackSize()const noexcept{
#include "notex_listbox_geometry_max_body.inc"
}
int ListBoxX::CaretFromEdge(){
#include "notex_listbox_geometry_caret_body.inc"
}
void ListBoxX::ResizeToCursor(){
#include "notex_listbox_geometry_resize_body.inc"
}
void ListBoxX::StartResize(WPARAM hitCode){
#include "notex_listbox_geometry_start_body.inc"
}
LRESULT ListBoxX::NcHitTest(WPARAM wParam,LPARAM lParam)const{
#include "notex_listbox_geometry_hit_body.inc"
}
void ListBoxX::CentreItem(int n){
#include "notex_listbox_geometry_centre_body.inc"
}
#undef ListBoxX
bool Equal(const Model&a,const Model&b){return a.position==b.position&&a.rcPreSize==b.rcPreSize&&a.dragOffset==b.dragOffset&&a.resizeHit==b.resizeHit&&a.top==b.top&&a.aveCharWidth==b.aveCharWidth&&a.events==b.events;}
// ResizeToCursor uses std::clamp: maximum track size must be at least the
// minimum. Keep zero-item cases for the other operations, and compare only
// defined C++ clamp inputs. Test the Rust empty-list fallback separately.
bool Compare(){size_t cases=0;for(int seed=0;seed<600;++seed)for(int kind=0;kind<10;++kind)for(int fail=-1;fail<8;++fail){if(fail!=-1&&(kind<=5||kind==6||kind==8||kind==9))continue;Original a;Owned b;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->throwAt=fail;e->lineHeight=1+seed%40;e->images={seed%7==0?0:seed%35,seed%25};e->maxItemCharacters=seed%80;e->aveCharWidth=seed%31;e->maxCharWidth=seed%24;e->dpi=72+seed%200;e->lti.count=kind==6?std::max(1,seed%60):seed%60;e->resizeHit=seed%23;e->nativeHit=seed%23-3;e->position=PRectangle(seed%9-10,seed%27-30,150+seed%37,seed%7==0?-4:100+seed%19);e->rcPreSize=PRectangle(-20,-30,400,250);e->location=Point(-10,seed%250-80);e->dragOffset=Point(1.5,-7.5);e->cursor={seed%800-400,seed%500-250};e->extent={200,seed%300-10};e->top=seed%20;}
auto run=[&](auto&e){active=&e;switch(kind){case 0:return int64_t(e.TextOffset());case 1:return int64_t(e.ItemHeight());case 2:return int64_t(e.MinClientWidth());case 3:{const auto p=e.MinTrackSize();return (int64_t(p.x)<<32)|uint32_t(p.y);}case 4:{const auto p=e.MaxTrackSize();return (int64_t(p.x)<<32)|uint32_t(p.y);}case 5:return int64_t(e.CaretFromEdge());case 6:e.ResizeToCursor();return int64_t(0);case 7:e.StartResize(seed%23);return int64_t(0);case 8:return int64_t(e.NcHitTest(seed,static_cast<LPARAM>(static_cast<uint32_t>(seed%500-250)<<16)));default:e.CentreItem(seed%80-5);return int64_t(0);}};int64_t ra=-1,rb=-1;bool fa=false,fb=false;try{ra=run(a);}catch(...){fa=true;}try{rb=run(b);}catch(...){fb=true;}if(fa!=fb||ra!=rb||!Equal(a,b)){std::fprintf(stderr,"listbox geometry mismatch seed=%d kind=%d fail=%d result=%lld/%lld ave=%u/%u events=%zu/%zu\n",seed,kind,fail,static_cast<long long>(ra),static_cast<long long>(rb),a.aveCharWidth,b.aveCharWidth,a.events.size(),b.events.size());for(auto[op,x,y]:a.events)std::fprintf(stderr," A%d %d %d\n",op,x,y);for(auto[op,x,y]:b.events)std::fprintf(stderr," B%d %d %d\n",op,x,y);return false;}++cases;}
// Empty lists violate the C++ clamp precondition. The Rust fallback must
// remain deterministic without invoking the undefined original expression.
{Owned empty;active=&empty;empty.seed=1;empty.resizeHit=HTBOTTOM;empty.lti.count=0;empty.position=PRectangle(0,0,150,100);empty.rcPreSize=PRectangle(-20,-30,400,250);empty.ResizeToCursor();
#ifdef _MSC_VER
constexpr double expectedTop=244;
#else
constexpr double expectedTop=234;
#endif
if(empty.position.top!=expectedTop||empty.position.bottom!=-24){std::fprintf(stderr,"empty-list fallback mismatch top=%g bottom=%g\n",empty.position.top,empty.position.bottom);return false;}++cases;}
for(int scale=1;scale<1000;++scale){const float f=scale/100.f;if(notex_listbox_scale(f)!=static_cast<int>(std::ceil(f)))return false;++cases;}
std::printf("PASS listbox geometry: %zu DPI/resize/caret/hit/centre/native-query-reentry/throws cases\n",cases);return true;}
}
void GetCursorPos(POINT*p){auto&e=*NotexListboxGeometryReference::active;e.Hit(1);*p=e.cursor;}
void SetCapture(HWND e){e->Hit(19);if(e->seed%5==0)e->resizeHit=99;}
LRESULT DefWindowProc(HWND e,unsigned int,WPARAM,LPARAM){e->Hit(22);if(e->seed%3==0)e->location.y-=2;return e->nativeHit;}
extern "C" bool notex_compare_listbox_geometry_reference(){return NotexListboxGeometryReference::Compare();}
