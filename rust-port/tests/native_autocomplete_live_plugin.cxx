// Private Windows UI-thread fixture, never installed into a user profile.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <cwchar>
#include <fstream>
#include <string>
#include <string_view>
#include <vector>
#include "PluginInterface.h"
static NppData host{};static FuncItem command{};static bool started=false;
static LRESULT edit(HWND e,UINT m,WPARAM w=0,LPARAM l=0){return SendMessageW(e,m,w,l);}
static std::string unhex(std::string_view text){std::string out;for(size_t i=0;i+1<text.size();i+=2){char b[3]{text[i],text[i+1],0};out+=static_cast<char>(std::strtoul(b,nullptr,16));}return out;}
static std::string hex(std::string_view text){constexpr char digits[]="0123456789abcdef";std::string out;for(unsigned char c:text){out+=digits[c>>4];out+=digits[c&15];}return out;}
static std::string document(HWND e){const auto n=edit(e,SCI_GETLENGTH);std::string text(static_cast<size_t>(n)+1,0);edit(e,SCI_GETTEXT,text.size(),reinterpret_cast<LPARAM>(text.data()));text.resize(static_cast<size_t>(n));return text;}
static std::string current(HWND e){const auto n=edit(e,SCI_AUTOCGETCURRENTTEXT);if(n<0||n>1024*1024)return "INVALID";std::string text(static_cast<size_t>(n)+1,0);edit(e,SCI_AUTOCGETCURRENTTEXT,0,reinterpret_cast<LPARAM>(text.data()));text.resize(static_cast<size_t>(n));return text;}
static HWND popup(){HWND found=nullptr;EnumThreadWindows(GetCurrentThreadId(),+[](HWND w,LPARAM opaque)->BOOL{wchar_t name[128]{};GetClassNameW(w,name,128);if(std::wcscmp(name,L"ListBoxX")==0){*reinterpret_cast<HWND*>(opaque)=w;return FALSE;}return TRUE;},reinterpret_cast<LPARAM>(&found));return found;}
static void snapshot(FILE*out,HWND e,unsigned id,const char*phase){const HWND p=popup(),child=p?GetWindow(p,GW_CHILD):nullptr;RECT r{};MINMAXINFO mm{};int hitTop=-99,hitBottom=-99;if(p){RedrawWindow(p,nullptr,nullptr,RDW_INVALIDATE|RDW_UPDATENOW|RDW_ALLCHILDREN);GetWindowRect(p,&r);SendMessageW(p,WM_GETMINMAXINFO,0,reinterpret_cast<LPARAM>(&mm));hitTop=static_cast<int>(SendMessageW(p,WM_NCHITTEST,0,MAKELPARAM(r.right-1,r.top+1)));hitBottom=static_cast<int>(SendMessageW(p,WM_NCHITTEST,0,MAKELPARAM(r.right-1,r.bottom-1)));}
const auto count=child?SendMessageW(child,LB_GETCOUNT,0,0):-1,selected=child?SendMessageW(child,LB_GETCURSEL,0,0):-1,top=child?SendMessageW(child,LB_GETTOPINDEX,0,0):-1,height=child?SendMessageW(child,LB_GETITEMHEIGHT,0,0):-1;
std::string items;if(child)for(int i=0;i<std::min<LRESULT>(count,256);++i){if(i)items+=',';items+=std::to_string(SendMessageW(child,LB_GETITEMDATA,i,0));}
std::fprintf(out,"%u\t%s\t%lld\t%lld\t%s\t%s\t%d\t%d\t%d\t%lld\t%lld\t%lld\t%lld\t%ld\t%ld\t%ld\t%ld\t%d\t%d\t%s\n",id,phase,static_cast<long long>(edit(e,SCI_AUTOCACTIVE)),static_cast<long long>(edit(e,SCI_AUTOCGETCURRENT)),hex(current(e)).c_str(),hex(document(e)).c_str(),p!=nullptr,r.right-r.left,r.bottom-r.top,static_cast<long long>(count),static_cast<long long>(selected),static_cast<long long>(top),static_cast<long long>(height),mm.ptMaxTrackSize.x,mm.ptMaxTrackSize.y,mm.ptMinTrackSize.x,mm.ptMinTrackSize.y,hitTop,hitBottom,items.c_str());std::fflush(out);}
static void run(){wchar_t request[32768]{},result[32768]{};GetEnvironmentVariableW(L"NOTEX_AUTOC_LIVE_REQUEST",request,32768);GetEnvironmentVariableW(L"NOTEX_AUTOC_LIVE_RESULT",result,32768);std::ifstream input(request);FILE*out=_wfopen(result,L"wb");if(!out)return;
// Fractional popup bounds are translated to screen coordinates before integer
// sizing. Compare both executables at the same origin instead of Windows' cascade.
if(!SetWindowPos(host._nppHandle,nullptr,100,100,1000,700,SWP_NOACTIVATE|SWP_NOZORDER)){std::fprintf(out,"ERROR\tfixed-host-position:%lu\n",GetLastError());std::fclose(out);PostMessageW(host._nppHandle,WM_CLOSE,0,0);return;}
// Inputs below are synchronous messages to a private editor. Start without
// keyboard focus so unrelated desktop activation cannot cancel a popup mid-case.
SetFocus(nullptr);
if(GetFocus()!=nullptr){std::fprintf(out,"ERROR\tprivate-thread-focus\n");std::fclose(out);PostMessageW(host._nppHandle,WM_CLOSE,0,0);return;}
const HWND e=host._scintillaMainHandle;std::string line;
while(std::getline(input,line)){if(!line.empty()&&line.back()=='\r')line.pop_back();std::vector<std::string>f;size_t start=0;for(;;){const auto end=line.find('\t',start);f.push_back(line.substr(start,end==std::string::npos?end:end-start));if(end==std::string::npos)break;start=end+1;}if(f.size()!=16){std::fprintf(out,"ERROR\trequest-fields:%zu\n",f.size());break;}auto number=[&](size_t n){return std::strtoll(f[n].c_str(),nullptr,10);};const unsigned id=static_cast<unsigned>(number(0));const auto list=unhex(f[13]),prefix=unhex(f[14]),text=unhex(f[15]);
edit(e,SCI_AUTOCCANCEL);edit(e,SCI_SETREADONLY,0);edit(e,SCI_SETUNDOCOLLECTION,0);edit(e,SCI_CLEARALL);edit(e,SCI_SETCODEPAGE,number(1));edit(e,SCI_SETTECHNOLOGY,number(2));edit(e,SCI_ADDTEXT,text.size(),reinterpret_cast<LPARAM>(text.data()));edit(e,SCI_GOTOPOS,text.size());edit(e,SCI_SETUNDOCOLLECTION,1);edit(e,SCI_EMPTYUNDOBUFFER);edit(e,SCI_SETSAVEPOINT);
edit(e,SCI_AUTOCSETOPTIONS,number(3));edit(e,SCI_AUTOCSETORDER,number(4));edit(e,SCI_AUTOCSETIGNORECASE,number(5));edit(e,SCI_AUTOCSETCASEINSENSITIVEBEHAVIOUR,number(6));edit(e,SCI_AUTOCSETAUTOHIDE,number(7));edit(e,SCI_AUTOCSETMAXWIDTH,number(8));edit(e,SCI_AUTOCSETMAXHEIGHT,number(9));edit(e,SCI_AUTOCSETSEPARATOR,number(10));edit(e,SCI_AUTOCSETTYPESEPARATOR,number(11));edit(e,SCI_AUTOCSETCHOOSESINGLE,0);edit(e,SCI_CLEARREGISTEREDIMAGES);
unsigned char pixels[11*13*4];for(size_t i=0;i<sizeof(pixels);++i)pixels[i]=static_cast<unsigned char>(i*17);edit(e,SCI_RGBAIMAGESETWIDTH,11);edit(e,SCI_RGBAIMAGESETHEIGHT,13);for(int image=0;image<4;++image)edit(e,SCI_REGISTERRGBAIMAGE,image,reinterpret_cast<LPARAM>(pixels));
edit(e,SCI_AUTOCSHOW,number(12),reinterpret_cast<LPARAM>(list.c_str()));snapshot(out,e,id,"show");edit(e,SCI_AUTOCSELECT,0,reinterpret_cast<LPARAM>(prefix.c_str()));snapshot(out,e,id,"select");SendMessageW(e,WM_KEYDOWN,VK_DOWN,0);SendMessageW(e,WM_KEYDOWN,VK_DOWN,0);snapshot(out,e,id,"down2");if(HWND p=popup()){SendMessageW(p,WM_MOUSEWHEEL,MAKEWPARAM(0,WHEEL_DELTA),0);RECT r{};GetWindowRect(p,&r);SetWindowPos(p,nullptr,0,0,r.right-r.left+17,r.bottom-r.top+7,SWP_NOMOVE|SWP_NOACTIVATE|SWP_NOZORDER);}snapshot(out,e,id,"wheel-resize");edit(e,SCI_AUTOCCOMPLETE);snapshot(out,e,id,"complete");edit(e,SCI_UNDO);snapshot(out,e,id,"undo");edit(e,SCI_AUTOCCANCEL);snapshot(out,e,id,"cancel");}
std::fclose(out);edit(e,SCI_SETSAVEPOINT);PostMessageW(host._nppHandle,WM_CLOSE,0,0);}
static void CALLBACK tick(HWND,UINT,UINT_PTR timer,DWORD){KillTimer(nullptr,timer);run();}
extern "C" __declspec(dllexport) BOOL isUnicode(){return TRUE;}
extern "C" __declspec(dllexport) const wchar_t*getName(){return L"Private completion fixture";}
extern "C" __declspec(dllexport) void setInfo(NppData value){host=value;std::wcscpy(command._itemName,L"Private completion fixture");command._pFunc=run;}
extern "C" __declspec(dllexport) FuncItem*getFuncsArray(int*count){*count=1;return &command;}
extern "C" __declspec(dllexport) void beNotified(SCNotification*n){if(n->nmhdr.code==NPPN_READY&&!started){started=true;SetTimer(nullptr,0,30,tick);}}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
