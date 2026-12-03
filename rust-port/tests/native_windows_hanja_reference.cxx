#define NOMINMAX
#include <windows.h>
#include <ole2.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsHanjaFixtureState{std::function<HRESULT(LPCOLESTR,CLSID *)> clsid;std::function<HRESULT(REFCLSID,DWORD,REFIID,LPVOID *)> create;}
HRESULT NotexWindowsHanjaClass(LPCOLESTR name,CLSID *out){return NotexWindowsHanjaFixtureState::clsid(name,out);}
HRESULT NotexWindowsHanjaCreate(REFCLSID id,LPUNKNOWN,DWORD kind,REFIID iid,LPVOID *out){return NotexWindowsHanjaFixtureState::create(id,kind,iid,out);}
#define CLSIDFromProgID NotexWindowsHanjaClass
#define CoCreateInstance NotexWindowsHanjaCreate
namespace NotexWindowsHanjaFixture{
enum HANJA_TYPE{HANJA_UNKNOWN=0,HANJA_K0=1,HANJA_K1=2,HANJA_OTHER=3};
const GUID IID_IHanjaDic={0xad75f3ac,0x18cd,0x48c6,{0xa2,0x7d,0xf1,0xe9,0xa7,0xdc,0xe4,0x32}};
using Event=std::tuple<int,int,int>;
std::vector<Event> events;int flags=0;
struct IHanjaDic;std::vector<IHanjaDic *> alive;
struct IHanjaDic{int id;explicit IHanjaDic(int value):id(value){}void Release(){events.emplace_back(0,id,0);alive.erase(std::find(alive.begin(),alive.end(),this));delete this;}HRESULT OpenMainDic(){events.emplace_back(1,id,0);return flags&(id?8:4)?E_FAIL:flags&2048?S_FALSE:S_OK;}HRESULT CloseMainDic(){events.emplace_back(2,id,0);return E_FAIL;}HRESULT GetHanjaType(unsigned short c,HANJA_TYPE *type){events.emplace_back(3,c,0);if(!(flags&4096))*type=static_cast<HANJA_TYPE>(flags&256?-1:c%5);return flags&128?E_FAIL:flags&2048?S_FALSE:S_OK;}HRESULT HanjaToHangul(BSTR input,BSTR *output){const wchar_t c=input?input[0]:0;events.emplace_back(4,c,0);const wchar_t characters[]={wchar_t(0xac00+c%11172),wchar_t(0xb098),0};*output=::SysAllocStringLen(characters,flags&1024?2:1);return flags&512?E_FAIL:flags&2048?S_FALSE:S_OK;}};
struct UnknownReleaser{void operator()(IHanjaDic *p)const noexcept{p->Release();}};
struct ScopedBSTR{BSTR value=nullptr;ScopedBSTR()noexcept=default;explicit ScopedBSTR(OLECHAR c)noexcept{events.emplace_back(5,c,0);value=::SysAllocStringLen(&c,1);}~ScopedBSTR(){events.emplace_back(6,value?value[0]:-1,0);::SysFreeString(value);}BSTR get()const noexcept{return value;}void reset(BSTR p=nullptr)noexcept{events.emplace_back(7,value?value[0]:-1,p?p[0]:-1);::SysFreeString(value);value=p;}};
namespace Original{
#include "notex_reference_windows_hanja.inc"
}
namespace Port{
#include "notex_windows_hanja_adapter.inc"
}
struct Result{std::vector<Event> events;std::wstring text;bool changed=false;int alive=0;bool operator==(const Result &b)const{return events==b.events&&text==b.text&&changed==b.changed&&alive==b.alive;}};
Result Run(bool port,std::wstring text,int mask){flags=mask;events.clear();NotexWindowsHanjaFixtureState::clsid=[](LPCOLESTR name,CLSID *out){const int id=name[0]==L'i'?0:1;events.emplace_back(8,id,0);out->Data1=id;return flags&(id?2:1)?E_FAIL:S_OK;};NotexWindowsHanjaFixtureState::create=[](REFCLSID clsid,DWORD kind,REFIID iid,LPVOID *out){const int id=clsid.Data1;events.emplace_back(9,id,kind);if(iid.Data1!=IID_IHanjaDic.Data1)std::abort();if(flags&(id?32:16)){*out=nullptr;return E_FAIL;}if(flags&64){*out=nullptr;return S_OK;}auto *instance=new IHanjaDic(id);alive.push_back(instance);*out=instance;return S_OK;};Result result;result.changed=port?Port::GetHangulOfHanja(text):Original::GetHangulOfHanja(text);result.events=events;result.text=std::move(text);result.alive=static_cast<int>(alive.size());for(auto *object:alive)delete object;alive.clear();return result;}
extern "C" bool notex_compare_windows_hanja_reference(){size_t cases=0;const std::vector<std::wstring> texts={L"",L"A",L"abc",L"\x4e00\x4e01\x4e02\x4e03\x4e04",std::wstring(L"a\0\x4e00",3),L"\xd83d\xdc00",L"\xac00\xac01\x3400"};for(int mask=0;mask<8192;++mask)for(const auto &text:texts){if(!(Run(false,text,mask)==Run(true,text,mask))){std::fprintf(stderr,"Hanja controller mismatch flags=%d size=%zu\n",mask,text.size());return false;}++cases;}for(unsigned int c=0;c<65536;++c){const std::wstring text(1,static_cast<wchar_t>(c));if(!(Run(false,text,0)==Run(true,text,0)))return false;++cases;}std::printf("Windows Hanja COM/fallback/conversion original differential passed: %zu cases\n",cases);return true;}
}
