using namespace Scintilla;using namespace Scintilla::Internal;
constexpr int pointsPerInch=72,stackBufferLength=400;
struct SurfaceGDI;
struct Trace{
 std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t,ptrdiff_t,std::string>>events;int fail=-1,fitLimit=-1;bool sdkSuccess=true,wrongFont=false;int bkMode=OPAQUE;SurfaceGDI*owner=nullptr;
 void(*mutate)(Trace*)=nullptr;int mutateAt=0;int*lastFit=nullptr;SIZE*lastSize=nullptr;double*caller=nullptr;size_t callerLength=0;
 void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,ptrdiff_t c=0,std::string text={},bool throws=true){events.emplace_back(op,a,b,c,std::move(text));if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(this);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("GDI text failure");}
};
inline Trace*activeTrace=nullptr;
template<typename T,int Standard>struct VarBuffer{
 std::vector<T>owned;T*buffer;
 explicit VarBuffer(size_t length):owned(length),buffer(owned.data()){activeTrace->Hit(0,std::is_same_v<T,wchar_t>,length);}
 ~VarBuffer()noexcept{activeTrace->Hit(1,std::is_same_v<T,wchar_t>,std::uncaught_exceptions(),0,{},false);}
};
class TextWide:public VarBuffer<wchar_t,stackBufferLength>{public:int tlen;TextWide(std::string_view text,int page):VarBuffer<wchar_t,stackBufferLength>(text.length()){activeTrace->Hit(2,page,text.length());tlen=static_cast<int>(UTF16FromUTF8(text,buffer,text.length()));}};
using TextPositionsI=VarBuffer<int,stackBufferLength>;
struct SurfaceGDI{
 static constexpr int maxWidthMeasure=INT_MAX,maxLenText=65535;SurfaceMode mode{65001,false};HDC hdc=reinterpret_cast<HDC>(1);HPEN pen=reinterpret_cast<HPEN>(2);HBRUSH brush=reinterpret_cast<HBRUSH>(3);int dpi=144;Trace trace;
 SurfaceGDI(){trace.owner=this;activeTrace=&trace;}void SetFont(const Font*){trace.Hit(3);if(trace.wrongFont)throw std::runtime_error("wrong font");}int LogPixelsY(){trace.Hit(4);return dpi;}
 void DrawTextCommon(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,UINT fuOptions);void DrawTextNoClip(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore,ColourRGBA back);void DrawTextClipped(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore,ColourRGBA back);void DrawTextTransparent(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore);
 void MeasureWidths(const Font*font_,std::string_view text,XYPOSITION*positions);XYPOSITION WidthText(const Font*font_,std::string_view text);
 void DrawTextCommonUTF8(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,UINT fuOptions);void DrawTextNoClipUTF8(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore,ColourRGBA back);void DrawTextClippedUTF8(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore,ColourRGBA back);void DrawTextTransparentUTF8(PRectangle rc,const Font*font_,XYPOSITION ybase,std::string_view text,ColourRGBA fore);
 void MeasureWidthsUTF8(const Font*font_,std::string_view text,XYPOSITION*positions);XYPOSITION WidthTextUTF8(const Font*font_,std::string_view text);
 XYPOSITION Ascent(const Font*font_);XYPOSITION Descent(const Font*font_);XYPOSITION InternalLeading(const Font*font_);XYPOSITION Height(const Font*font_);XYPOSITION AverageCharWidth(const Font*font_);
 void SetClip(PRectangle rc);void PopClip();void FlushCachedState();int DeviceHeightFont(int points);std::unique_ptr<IScreenLineLayout>Layout(const IScreenLine*);
};
inline RECT RectFromPRectangle(PRectangle rect)noexcept{return RECT{static_cast<LONG>(rect.left),static_cast<LONG>(rect.top),static_cast<LONG>(rect.right),static_cast<LONG>(rect.bottom)};}
