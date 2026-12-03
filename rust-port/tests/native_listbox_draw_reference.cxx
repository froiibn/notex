#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "Geometry.h"
#include "notex_listbox_draw_ffi.h"
#if !defined(NOTEX_TEST_NO_D2D)
#define USE_D2D 1
#endif
using Scintilla::Internal::PRectangle;using Scintilla::Internal::Point;using Scintilla::Internal::ColourRGBA;using Scintilla::Internal::XYPOSITION;
using LONG=int32_t;using HRESULT=int32_t;using FLOAT=float;
struct RECT{LONG left,top,right,bottom;};struct SIZE{LONG cx,cy;};struct POINT{LONG x,y;};
struct DRAWITEMSTRUCT{unsigned int itemAction=1,itemState=0,itemID=0;void*hDC=nullptr;RECT rcItem{};};
constexpr int ODA_DRAWENTIRE=1,ODA_SELECT=2,ODS_SELECTED=1,COLOR_WINDOW=5,COLOR_HIGHLIGHT=13,COLOR_HIGHLIGHTTEXT=14,COLOR_WINDOWTEXT=8;constexpr unsigned int SRCCOPY=0xcc0020;
constexpr float dpiDefault=96.f;
#define FAILED(hr) ((hr)<0)
#define SUCCEEDED(hr) ((hr)>=0)
constexpr int D2D1_RENDER_TARGET_TYPE_DEFAULT=0,DXGI_FORMAT_B8G8R8A8_UNORM=87,D2D1_ALPHA_MODE_PREMULTIPLIED=1;
struct D2D1_RENDER_TARGET_PROPERTIES{int type,format,alpha;float x,y;};
namespace D2D1{struct PixelFormat{int format,alpha;};D2D1_RENDER_TARGET_PROPERTIES RenderTargetProperties(int t,PixelFormat p,float x,float y){return {t,p.format,p.alpha,x,y};}}
PRectangle PRectangleFromRECT(RECT r){return PRectangle::FromInts(r.left,r.top,r.right,r.bottom);}SIZE SizeOfRect(RECT r){return {r.right-r.left,r.bottom-r.top};}
namespace NotexListboxDrawReference{struct Model;}
void BitBlt(void*,int,int,int,int,void*,int,int,unsigned int);void StretchBlt(void*,int,int,int,int,void*,int,int,int,int,unsigned int);
namespace NotexListboxDrawReference{
struct Model;Model*active=nullptr;
struct SurfaceMode{int code;bool bidirectional;SurfaceMode(int c,bool b):code(c),bidirectional(b){}};
struct RGBAImage{int GetWidth()const{return 17;}int GetHeight()const{return 19;}const unsigned char*Pixels()const{return reinterpret_cast<const unsigned char*>("rgba");}};
struct ImageSet{RGBAImage image;bool present=false;const RGBAImage*Get(int)const{return present?&image:nullptr;}int GetWidth()const{return 23;}};
struct ListItemData{const char*text;int pixId;};struct Storage{ListItemData Get(size_t index)const{return {index%2?"hello":"\xe3\x81\x82",static_cast<int>(index%4)-1};}};
struct Surface{Model*owner;explicit Surface(Model*o):owner(o){}static std::unique_ptr<Surface>Allocate(int);void SetMode(SurfaceMode);void Init(void*,void*);void FillRectangle(PRectangle,ColourRGBA);double Ascent(int*);void DrawTextClipped(PRectangle,int*,double,const char*,ColourRGBA,ColourRGBA);void DrawRGBAImage(PRectangle,int,int,const unsigned char*);};
struct Target{Model*owner;void BeginDraw();HRESULT EndDraw();HRESULT BindDC(void*,const RECT*);};
struct TargetPtr{std::shared_ptr<Target>value;explicit operator bool()const{return !!value;}Target*operator->()const{return value.get();}Target*Get()const{return value.get();}};
struct Bitmap{Model*owner;bool valid=false;void Create(void*,int,int,void*);explicit operator bool()const{return valid;}void*DC()const{return reinterpret_cast<void*>(1);}};
struct Graphics{Model*owner;Bitmap bm{owner};std::unique_ptr<Surface>pixmapLine;TargetPtr pBMDCTarget;void Release()noexcept;};
struct Options{std::optional<ColourRGBA>back,backSelected,fore,foreSelected;};
namespace Technology{constexpr int Default=0;}
struct Model{int seed=0,throwAt=-1,technology=0,codePage=65001;Graphics graphics{this};ImageSet images;Storage lti;Options options;std::unique_ptr<int>fontWin=std::make_unique<int>(1);DRAWITEMSTRUCT*draw=nullptr;std::vector<std::tuple<int,std::array<double,6>,std::string>>events;
static constexpr POINT ItemInset{0,0},ImageInset{1,0},TextInset{2,0};
void Hit(int op,std::array<double,6>r={},std::string s={}){events.emplace_back(op,r,std::move(s));if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("draw failure");}
int GetFirstIntegralMultipleDeviceScaleFactor(){Hit(30);return 1+seed%3;}POINT GetClientExtent(){Hit(31);return {100+seed%100,55};}int ItemHeight(){Hit(32);return 20+seed%9;}int TextOffset(){Hit(8);if(seed%11==0&&draw)draw->itemState^=ODS_SELECTED;return seed%4==0?0:25;}void*GetID(){Hit(50);return this;}
};
ColourRGBA ColourElement(std::optional<ColourRGBA> c,int system){active->Hit(10,{double(system)});return c?c->Opaque():ColourRGBA(static_cast<unsigned int>(system*123));}
void Graphics::Release()noexcept{owner->events.emplace_back(3,std::array<double,6>{},"");pixmapLine.reset();pBMDCTarget.value.reset();bm.valid=false;}
void Bitmap::Create(void*,int w,int h,void*){owner->Hit(33,{double(w),double(h)});valid=owner->seed%7!=0;}
std::unique_ptr<Surface>Surface::Allocate(int t){active->Hit(35,{double(t)});if(active->seed%17==0)active->codePage=932;return std::make_unique<Surface>(active);}
void Surface::SetMode(SurfaceMode mode){owner->Hit(36,{double(mode.code)});}
void Surface::Init(void*handle,void*id){owner->Hit(43,{handle==owner->graphics.pBMDCTarget.Get()?1.:0.,id==owner?1.:0.});}
void Surface::FillRectangle(PRectangle r,ColourRGBA c){owner->Hit(11,{r.left,r.top,r.right,r.bottom,double(c.AsInteger())});if(owner->seed%13==0&&owner->draw)owner->draw->itemID+=1;}
double Surface::Ascent(int*){owner->Hit(13);return 12.75;}
void Surface::DrawTextClipped(PRectangle r,int*,double y,const char*t,ColourRGBA fore,ColourRGBA back){owner->Hit(14,{r.left,r.top,r.right,r.bottom,y,double(fore.AsInteger())},std::string(t)+":"+std::to_string(back.AsInteger()));if(owner->seed%19==0&&owner->draw)owner->draw->rcItem.right+=3;}
void Surface::DrawRGBAImage(PRectangle r,int w,int h,const unsigned char*){owner->Hit(17,{r.left,r.top,r.right,r.bottom,double(w),double(h)});}
void Target::BeginDraw(){owner->Hit(5);}
HRESULT Target::EndDraw(){owner->Hit(18);return owner->seed%5==0?-1:0;}
HRESULT Target::BindDC(void*,const RECT*r){owner->Hit(41,{double(r->right),double(r->bottom)});return owner->seed%11==0?-2:0;}
bool LoadD2D(){active->Hit(38);return active->seed%3!=0;}
HRESULT CreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*p,TargetPtr&target){active->Hit(39,{p->x,p->y,double(p->format),double(p->alpha)});if(active->seed%13!=0)target.value=std::make_shared<Target>(Target{active});return active->seed%17==0?-1:0;}
struct Original:Model{void Draw(DRAWITEMSTRUCT*);void AllocateBitMap();};struct Owned:Model{void Draw(DRAWITEMSTRUCT*);void AllocateBitMap();};
#define ListBoxX Original
#include "notex_reference_listbox_draw.inc"
#include "notex_reference_listbox_allocate.inc"
#undef ListBoxX
#define ListBoxX Owned
void ListBoxX::Draw(DRAWITEMSTRUCT*pDrawItem){
#include "notex_listbox_draw_body.inc"
}
void ListBoxX::AllocateBitMap(){
#include "notex_listbox_allocate_body.inc"
}
#undef ListBoxX
bool Compare(){size_t cases=0;for(int seed=0;seed<400;++seed)for(int kind=0;kind<2;++kind)for(int fail=-1;fail<28;++fail){Original a;Owned b;DRAWITEMSTRUCT da,db;da.itemAction=db.itemAction=seed%5;da.itemState=db.itemState=seed%2;da.itemID=db.itemID=seed%7;da.rcItem=db.rcItem={-7,13,93,47};for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->throwAt=fail;e->technology=seed%4;e->images.present=seed%2;e->graphics.bm.valid=seed%3==0;if(seed%5==0)e->graphics.pixmapLine=std::make_unique<Surface>(e);
#if defined(USE_D2D)
if(seed%7==0)e->graphics.pBMDCTarget.value=std::make_shared<Target>(Target{e});
#endif
if(seed%3==0)e->options.back=ColourRGBA(0x12abcdef);
if(seed%7==0)e->options.foreSelected=ColourRGBA(0x01335577);
}
a.draw=&da;b.draw=&db;bool fa=false,fb=false;try{active=&a;if(kind==0)a.Draw(&da);else a.AllocateBitMap();}catch(...){fa=true;}try{active=&b;if(kind==0)b.Draw(&db);else b.AllocateBitMap();}catch(...){fb=true;}
if(fa!=fb||a.events!=b.events||a.graphics.bm.valid!=b.graphics.bm.valid||bool(a.graphics.pixmapLine)!=bool(b.graphics.pixmapLine)||bool(a.graphics.pBMDCTarget)!=bool(b.graphics.pBMDCTarget)||a.codePage!=b.codePage){std::fprintf(stderr,"listbox draw mismatch seed=%d kind=%d fail=%d events=%zu/%zu\n",seed,kind,fail,a.events.size(),b.events.size());for(const auto&[op,v,t]:a.events)std::fprintf(stderr," A%d %.1f %.1f %.1f %.1f %.1f %.1f %s\n",op,v[0],v[1],v[2],v[3],v[4],v[5],t.c_str());for(const auto&[op,v,t]:b.events)std::fprintf(stderr," B%d %.1f %.1f %.1f %.1f %.1f %.1f %s\n",op,v[0],v[1],v[2],v[3],v[4],v[5],t.c_str());return false;}++cases;}
std::printf("PASS listbox draw: %zu owner-draw/selection/scale/image/bitmap/D2D-failure/partial-throw cases\n",cases);return true;}
}
void BitBlt(void*,int x,int y,int w,int h,void*,int,int,unsigned int){NotexListboxDrawReference::active->Hit(19,{double(x),double(y),double(w),double(h)});}
void StretchBlt(void*,int x,int y,int w,int h,void*,int,int,int sw,int sh,unsigned int){NotexListboxDrawReference::active->Hit(20,{double(x),double(y),double(w),double(h),double(sw),double(sh)});}
extern "C" bool notex_compare_listbox_draw_reference(){return NotexListboxDrawReference::Compare();}
