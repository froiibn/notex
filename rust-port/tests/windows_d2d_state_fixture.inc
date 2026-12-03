// Independent, observable COM boundary for pristine extracted method bodies.
using namespace Scintilla;using namespace Scintilla::Internal;
using FLOAT=float;
enum D2D1_ALPHA_MODE{D2D1_ALPHA_MODE_UNKNOWN,D2D1_ALPHA_MODE_PREMULTIPLIED,D2D1_ALPHA_MODE_STRAIGHT,D2D1_ALPHA_MODE_IGNORE};
enum D2D1_TEXT_ANTIALIAS_MODE{D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,D2D1_TEXT_ANTIALIAS_MODE_ALIASED};
enum D2D1_ANTIALIAS_MODE{D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,D2D1_ANTIALIAS_MODE_ALIASED};
constexpr int DXGI_FORMAT_UNKNOWN=0,D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE=0;
constexpr float dpiDefault=96;
constexpr int pointsPerInch=72;
struct D2D1_RECT_F{float left,top,right,bottom;};
struct D2D1_SIZE_F{float width,height;};
struct D2D1_PIXEL_FORMAT{int format=0;D2D1_ALPHA_MODE alphaMode{};};
struct D2D_COLOR_F{float r,g,b,a;};
namespace D2D1{inline D2D1_SIZE_F SizeF(float width,float height){return {width,height};}}
namespace D2DTrace{
inline std::vector<std::vector<double>>events;
inline unsigned failures=0;inline int mutation=0;inline int*clips=nullptr;
inline void Hit(int op,std::initializer_list<double>values={}){events.emplace_back();events.back().push_back(op);events.back().insert(events.back().end(),values);}
inline HRESULT Result(unsigned bit){return failures&(1U<<bit)?E_FAIL:S_OK;}
}
struct ID2D1SolidColorBrush{
 int id=9;
 void SetColor(D2D_COLOR_F c){D2DTrace::Hit(21,{c.r,c.g,c.b,c.a});}
};
struct TestRenderingParams{int id=1;};
template<class T>struct D2DPointer{
 T*pointer=nullptr;D2DPointer()=default;D2DPointer(std::nullptr_t){};D2DPointer(T*value):pointer(value){}
 operator bool()const{return pointer!=nullptr;}T*operator->()const{return pointer;}T*Get()const{return pointer;}
 T**GetAddressOf(){return &pointer;}T**operator&(){return &pointer;}
 D2DPointer&operator=(T*value){pointer=value;return *this;}D2DPointer&operator=(std::nullptr_t){pointer=nullptr;return *this;}
};
struct ID2D1RenderTarget{
 int id=1;float dpiX=144,dpiY=192;
 D2D1_PIXEL_FORMAT GetPixelFormat()const{D2DTrace::Hit(0,{double(id)});return {87,D2D1_ALPHA_MODE_PREMULTIPLIED};}
 HRESULT CreateCompatibleRenderTarget(const D2D1_SIZE_F*size,void*,const D2D1_PIXEL_FORMAT*format,int options,ID2D1RenderTarget**out){D2DTrace::Hit(1,{double(id),size->width,size->height,double(format->format),double(format->alphaMode),double(options)});*out=D2DTrace::Result(0)<0?nullptr:this;return D2DTrace::Result(0);}
 void GetDpi(float*x,float*y)const{D2DTrace::Hit(2,{double(id)});*x=dpiX;*y=dpiY;}
 void BeginDraw(){D2DTrace::Hit(3,{double(id)});}
 void EndDraw(){D2DTrace::Hit(4,{double(id)});}
 void PopAxisAlignedClip(){D2DTrace::Hit(5,{double(id)});if(D2DTrace::mutation==1&&D2DTrace::clips&&*D2DTrace::clips==2)*D2DTrace::clips=1;}
 HRESULT CreateSolidColorBrush(D2D_COLOR_F c,ID2D1SolidColorBrush**out){D2DTrace::Hit(6,{double(id),c.r,c.g,c.b,c.a});static ID2D1SolidColorBrush brush;*out=&brush;return D2DTrace::Result(1);}
 void SetTextRenderingParams(TestRenderingParams*p){D2DTrace::Hit(7,{double(id),double(p->id)});}
 void SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE mode){D2DTrace::Hit(8,{double(id),double(mode)});}
 void PushAxisAlignedClip(D2D1_RECT_F rc,D2D1_ANTIALIAS_MODE mode){D2DTrace::Hit(9,{double(id),rc.left,rc.top,rc.right,rc.bottom,double(mode)});}
 void Flush(){D2DTrace::Hit(10,{double(id)});}
};
struct RenderingParams{D2DPointer<TestRenderingParams>defaultRenderingParams,customRenderingParams;};
inline unsigned DpiForWindow(WindowID window){D2DTrace::Hit(11,{double(reinterpret_cast<intptr_t>(window))});return D2DTrace::failures&4?0:144;}
inline D2D1_RECT_F RectangleFromPRectangle(PRectangle rc){return {float(rc.left),float(rc.top),float(rc.right),float(rc.bottom)};}
inline D2D_COLOR_F ColorFromColourAlpha(ColourRGBA c){return {c.GetRedComponent(),c.GetGreenComponent(),c.GetBlueComponent(),c.GetAlphaComponent()};}
struct SurfaceD2D{
 SurfaceMode mode;D2DPointer<ID2D1RenderTarget>pRenderTarget,pBitmapRenderTarget;int clipsActive=0;D2DPointer<ID2D1SolidColorBrush>pBrush;
 static constexpr FontQuality invalidFontQuality=FontQuality::QualityMask;FontQuality fontQuality=invalidFontQuality;int logPixelsY=96,deviceScaleFactor=1;std::shared_ptr<RenderingParams>renderingParams;
 SurfaceD2D()=default;SurfaceD2D(ID2D1RenderTarget*pRenderTargetCompatible,int width,int height,SurfaceMode mode_,int logPixelsY_)noexcept;
 void Clear()noexcept;void Release()noexcept{Clear();}void SetScale(WindowID wid)noexcept;int SupportsFeature(Supports feature)noexcept;bool Initialised();void Init(WindowID wid);void Init(SurfaceID sid,WindowID wid);
 void D2DPenColourAlpha(ColourRGBA fore)noexcept;void SetFontQuality(FontQuality extraFontFlag);void SetDeviceScaleFactor(const ID2D1RenderTarget*const pD2D1RenderTarget)noexcept;
 int LogPixelsY(){return logPixelsY;}int PixelDivisions();int DeviceHeightFont(int points);void SetClip(PRectangle rc);void PopClip();void FlushDrawing();
};
#ifndef NOTEX_D2D_POLICY_PORT
constexpr D2D1_TEXT_ANTIALIAS_MODE DWriteMapFontQuality(FontQuality q)noexcept{switch(q&FontQuality::QualityMask){case FontQuality::QualityNonAntialiased:return D2D1_TEXT_ANTIALIAS_MODE_ALIASED;case FontQuality::QualityAntialiased:return D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE;case FontQuality::QualityLcdOptimized:return D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE;default:return D2D1_TEXT_ANTIALIAS_MODE_DEFAULT;}}
#endif

