#define NOMINMAX
#include <windows.h>
#include <ole2.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <limits>
#include <tuple>
#include <vector>
namespace {
#define DECLARE_FORMATS struct ScintillaWin {struct{bool rectangular=false;}drag;CLIPFORMAT cfColumnSelect=44;bool DragIsRectangularOK(CLIPFORMAT)const noexcept;};struct FormatEnumerator{ULONG pos=0;std::vector<CLIPFORMAT> formats;HRESULT STDMETHODCALLTYPE Next(ULONG,FORMATETC *,ULONG *);HRESULT STDMETHODCALLTYPE Skip(ULONG);};struct DropSource{HRESULT STDMETHODCALLTYPE QueryContinueDrag(BOOL,DWORD);};struct DataObject{ScintillaWin *sci=nullptr;HRESULT STDMETHODCALLTYPE QueryGetData(FORMATETC *);HRESULT STDMETHODCALLTYPE GetCanonicalFormatEtc(FORMATETC *,FORMATETC *);};
namespace Original {DECLARE_FORMATS
#include "notex_reference_windows_formats.inc"
}
namespace Port {DECLARE_FORMATS
#include "notex_windows_formats_adapter.inc"
}
auto Fields(const FORMATETC &v){return std::make_tuple(v.cfFormat,reinterpret_cast<uintptr_t>(v.ptd),v.dwAspect,v.lindex,v.tymed);}
}
extern "C" bool notex_compare_windows_formats_reference(){size_t cases=0;
	for(size_t length=0;length<=16;++length)for(ULONG pos:{0ul,1ul,4ul,16ul,17ul,std::numeric_limits<ULONG>::max()})for(ULONG count=0;count<=20;++count)for(int flags=0;flags<8;++flags){Original::FormatEnumerator a;Port::FormatEnumerator b;a.pos=b.pos=pos;for(size_t i=0;i<length;++i){a.formats.push_back(static_cast<CLIPFORMAT>(13+i));b.formats.push_back(static_cast<CLIPFORMAT>(13+i));}std::vector<FORMATETC> first(24),second(24);for(auto &format:first)format={77,reinterpret_cast<DVTARGETDEVICE *>(0x77),7,9,13};second=first;ULONG fetchedA=77,fetchedB=77;const auto resultA=a.Next(count,flags&1?nullptr:first.data(),flags&2?nullptr:(flags&4?&a.pos:&fetchedA));const auto resultB=b.Next(count,flags&1?nullptr:second.data(),flags&2?nullptr:(flags&4?&b.pos:&fetchedB));if(resultA!=resultB||a.pos!=b.pos||fetchedA!=fetchedB)return false;for(size_t i=0;i<first.size();++i)if(Fields(first[i])!=Fields(second[i]))return false;if(a.Skip(count)!=b.Skip(count)||a.pos!=b.pos)return false;++cases;}
	Original::ScintillaWin first;Port::ScintillaWin second;Original::DataObject a;a.sci=&first;Port::DataObject b;b.sci=&second;
	for(CLIPFORMAT id:{CLIPFORMAT(0),CLIPFORMAT(13),CLIPFORMAT(44),CLIPFORMAT(0xffff)})for(bool rectangular:{false,true})for(bool device:{false,true})for(DWORD aspect=0;aspect<4;++aspect)for(LONG index=-2;index<2;++index)for(DWORD medium=0;medium<8;++medium){FORMATETC format={id,device?reinterpret_cast<DVTARGETDEVICE *>(0x77):nullptr,aspect,index,medium};first.drag.rectangular=second.drag.rectangular=rectangular;if(Original::IsValidFormatEtc(&format)!=Port::IsValidFormatEtc(&format)||Original::SupportedFormat(&format)!=Port::SupportedFormat(&format)||first.DragIsRectangularOK(id)!=second.DragIsRectangularOK(id)||a.QueryGetData(&format)!=b.QueryGetData(&format))return false;FORMATETC x=format,y=format;if(a.GetCanonicalFormatEtc(nullptr,&x)!=b.GetCanonicalFormatEtc(nullptr,&y)||Fields(x)!=Fields(y))return false;++cases;}
	Original::DropSource sourceA;Port::DropSource sourceB;for(BOOL escape:{FALSE,TRUE,BOOL(-1)})for(DWORD keys=0;keys<65536;++keys){if(sourceA.QueryContinueDrag(escape,keys)!=sourceB.QueryContinueDrag(escape,keys))return false;++cases;}
	std::printf("Windows clipboard-format/drag original differential passed: %zu cases\n",cases);return true;
}
