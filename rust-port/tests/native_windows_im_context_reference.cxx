#define NOMINMAX
#include <windows.h>
#include <imm.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
namespace NotexWindowsImContextFixtureState {using Event=std::tuple<int,DWORD,DWORD,bool>;std::vector<Event> events;bool valid=true,throwFont=false;LONG bytes=4;std::array<unsigned char,28> composition;std::array<unsigned char,32> candidate;std::array<unsigned char,92> font;}
HIMC NotexWindowsImContextGetContext(HWND){using namespace NotexWindowsImContextFixtureState;events.emplace_back(0,0,0,valid);return valid?reinterpret_cast<HIMC>(1):nullptr;}
BOOL NotexWindowsImContextReleaseContext(HWND,HIMC){NotexWindowsImContextFixtureState::events.emplace_back(1,0,0,false);return TRUE;}
LONG NotexWindowsImContextGetString(HIMC,DWORD kind,void *out,DWORD length){using namespace NotexWindowsImContextFixtureState;events.emplace_back(2,kind,length,out!=nullptr);if(out&&bytes>0&&length>0){const size_t count=std::min<size_t>(length,kind==GCS_COMPATTR?static_cast<size_t>(bytes):static_cast<size_t>(bytes/2)*2);for(size_t i=0;i<count;++i)static_cast<unsigned char *>(out)[i]=static_cast<unsigned char>(i*19+3);}return bytes;}
BOOL NotexWindowsImContextSetString(HIMC,DWORD kind,const void *,DWORD length,const void *,DWORD reading){NotexWindowsImContextFixtureState::events.emplace_back(3,kind,length,reading!=0);return TRUE;}
BOOL NotexWindowsImContextSetWindow(HIMC,const COMPOSITIONFORM *form){using namespace NotexWindowsImContextFixtureState;events.emplace_back(4,form->dwStyle,0,false);memcpy(composition.data(),form,composition.size());return TRUE;}
BOOL NotexWindowsImContextSetCandidate(HIMC,const CANDIDATEFORM *form){using namespace NotexWindowsImContextFixtureState;events.emplace_back(5,form->dwStyle,form->dwIndex,false);memcpy(candidate.data(),form,candidate.size());return TRUE;}
BOOL NotexWindowsImContextSetFont(HIMC,const LOGFONTW *form){using namespace NotexWindowsImContextFixtureState;events.emplace_back(6,0,0,false);memcpy(font.data(),form,font.size());return TRUE;}
BOOL NotexWindowsImContextNotify(HIMC,DWORD kind,DWORD value,DWORD last){NotexWindowsImContextFixtureState::events.emplace_back(7,kind,value,last!=0);return TRUE;}
LRESULT NotexWindowsImContextEscape(HKL,HIMC,UINT mode,void *ptr){NotexWindowsImContextFixtureState::events.emplace_back(8,mode,0,ptr!=nullptr);return 17;}
#define ImmGetContext NotexWindowsImContextGetContext
#define ImmReleaseContext NotexWindowsImContextReleaseContext
#define ImmGetCompositionStringW NotexWindowsImContextGetString
#define ImmSetCompositionStringW NotexWindowsImContextSetString
#define ImmSetCompositionWindow NotexWindowsImContextSetWindow
#define ImmSetCandidateWindow NotexWindowsImContextSetCandidate
#define ImmSetCompositionFontW NotexWindowsImContextSetFont
#define ImmNotifyIME NotexWindowsImContextNotify
#define ImmEscapeW NotexWindowsImContextEscape
namespace NotexWindowsImContextFixture {
constexpr int FontSizeMultiplier=100,pointsPerInch=72;
struct Point{double x,y;};struct PRectangle{double left,top,right,bottom;};
POINT POINTFromPoint(Point p)noexcept{return {static_cast<LONG>(p.x),static_cast<LONG>(p.y)};}
struct Style{int size=1000,weight=400;bool italic=false;const char *fontName="Mono";};struct ViewStyle{std::vector<Style> styles{Style{}};int zoomLevel=0;};
size_t UTF16FromUTF8(std::string_view text,wchar_t *out,size_t length){using namespace NotexWindowsImContextFixtureState;events.emplace_back(9,static_cast<DWORD>(text.size()),static_cast<DWORD>(length),false);if(throwFont)throw std::runtime_error("font conversion");const size_t count=std::min(text.size(),length);for(size_t i=0;i<count;++i)out[i]=static_cast<unsigned char>(text[i]);if(count<length)out[count]=0;return count;}
namespace Original {
#include "notex_reference_windows_im_context.inc"
}
namespace Port {
#include "notex_windows_im_context_adapter.inc"
}
struct Result{std::vector<NotexWindowsImContextFixtureState::Event> events;std::array<unsigned char,28> composition;std::array<unsigned char,32> candidate;std::array<unsigned char,92> font;std::vector<BYTE> attributes;std::wstring text;std::string error;int64_t value=0;bool operator==(const Result &b)const{return events==b.events&&composition==b.composition&&candidate==b.candidate&&font==b.font&&attributes==b.attributes&&text==b.text&&error==b.error&&value==b.value;}};
template<class C>Result Run(int mode,LONG bytes,double x,int height,int flags,int size,int zoom,UINT dpi){using namespace NotexWindowsImContextFixtureState;NotexWindowsImContextFixtureState::bytes=bytes;valid=flags&1;throwFont=flags&2;events.clear();composition.fill(0xa7);candidate.fill(0xa7);font.fill(0xa7);Result r;
	try{C context(nullptr);switch(mode){case 0:r.attributes=context.GetImeAttributes();break;case 1:r.value=context.GetCompositionStringLength(GCS_COMPSTR);break;case 2:r.text=context.GetCompositionString(GCS_RESULTSTR);break;case 3:context.SetCompositionWindow({x,x+3.7});break;case 4:context.SetCandidateWindowPos({x,x+3.7},{-10.5,0,100.9,400},height);break;case 5:{ViewStyle vs;vs.styles[0].size=size;vs.styles[0].weight=flags&4?900:400;vs.styles[0].italic=flags&8;const char *names[]={nullptr,"","Mono","VeryLongFontNameABCDEFGHIJKLMNOPQRSTUVWXYZ"};vs.styles[0].fontName=names[(flags>>4)&3];vs.zoomLevel=zoom;context.SetCompositionFont(vs,0,dpi);break;}case 6:context.Notify(flags&4);break;case 7:r.value=context.GetImeCaretPos();break;}}
	catch(const std::exception &e){r.error=e.what();}r.events=events;r.composition=composition;r.candidate=candidate;r.font=font;return r;}
extern "C" bool notex_compare_windows_im_context_reference(){size_t cases=0;
	for(int mode=0;mode<8;++mode)for(LONG bytes:{LONG(-3),LONG(-2),LONG(-1),LONG(0),LONG(1),LONG(2),LONG(4),LONG(8),LONG(16)})for(double x:{-100.9,-1.2,0.0,0.99,2.1,100.9})for(int height:{-8,0,1,15,16,44})for(int flags=0;flags<4;++flags){if(!(Run<Original::IMContext>(mode,bytes,x,height,flags,1000,0,144)==Run<Port::IMContext>(mode,bytes,x,height,flags,1000,0,144))){std::fprintf(stderr,"IM context mismatch mode=%d bytes=%ld x=%g height=%d flags=%d\n",mode,bytes,x,height,flags);return false;}++cases;}
	for(int size:{-1,100,200,1000,4000})for(int zoom:{-20,0,4})for(UINT dpi:{UINT(0),UINT(96),UINT(144),UINT(300),UINT(0xffffffff)})for(int flags=0;flags<64;++flags){if(!(Run<Original::IMContext>(5,4,0,16,flags,size,zoom,dpi)==Run<Port::IMContext>(5,4,0,16,flags,size,zoom,dpi)))return false;++cases;}
	std::printf("Windows IMContext buffer/geometry/font original differential passed: %zu cases\n",cases);return true;
}
}
