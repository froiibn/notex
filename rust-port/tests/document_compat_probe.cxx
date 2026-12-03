#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <string>
#include <vector>
#include "PluginInterface.h"
static NppData host{};
static FuncItem command{};
static bool reloadPrompt=false;
static void CALLBACK keep_recovery(HWND,UINT,UINT_PTR,DWORD){
    EnumThreadWindows(GetCurrentThreadId(),[](HWND window,LPARAM)->BOOL{
        wchar_t title[80]{};GetWindowTextW(window,title,80);
        if(IsWindowVisible(window) && lstrcmpW(title,L"Reload")==0){
            if(HWND no=GetDlgItem(window,IDNO)){reloadPrompt=true;PostMessageW(no,BM_CLICK,0,0);}
        }
        return TRUE;
    },0);
}
static std::wstring env(const wchar_t* name){std::vector<wchar_t> s(32768);DWORD n=GetEnvironmentVariableW(name,s.data(),DWORD(s.size()));return std::wstring(s.data(),n<s.size()?n:0);}
static LRESULT npp(UINT m,WPARAM w=0,LPARAM l=0){return SendMessageW(host._nppHandle,m,w,l);}
static LRESULT edit(UINT m,WPARAM w=0,LPARAM l=0){return SendMessageW(host._scintillaMainHandle,m,w,l);}
static std::string bytes(HWND view=nullptr){if(!view)view=host._scintillaMainHandle;size_t n=size_t(SendMessageW(view,SCI_GETTEXTLENGTH,0,0));std::string s(n+1,0);SendMessageW(view,SCI_GETTEXT,s.size(),LPARAM(s.data()));s.resize(n);return s;}
static void hex(FILE* file,const char* name,const std::string& data){std::fprintf(file,"%s=",name);for(unsigned char c:data)std::fprintf(file,"%02x",c);std::fputc('\n',file);}
static void CALLBACK dismiss_error(HWND,UINT,UINT_PTR,DWORD){
    EnumThreadWindows(GetCurrentThreadId(),[](HWND modal,LPARAM)->BOOL{
        wchar_t type[32]{};
        if(IsWindowVisible(modal) && GetClassNameW(modal,type,32) && lstrcmpW(type,L"#32770")==0){
            for(int id:{IDCANCEL,IDNO,IDOK})if(HWND button=GetDlgItem(modal,id)){PostMessageW(button,BM_CLICK,0,0);break;}
        }
        return TRUE;
    },0);
}
static void run(){
    const auto mode=env(L"NOTEX_DOC_MODE");
    const auto log=env(L"NOTEX_DOC_LOG");
    FILE* file=_wfopen(log.c_str(),L"wb");if(!file){ExitProcess(80);return;}
    std::fprintf(file,"encoding=%lld\ncodepage=%lld\nreadonly=%lld\n",(long long)npp(NPPM_GETBUFFERENCODING,npp(NPPM_GETCURRENTBUFFERID)),(long long)edit(SCI_GETCODEPAGE),(long long)edit(SCI_GETREADONLY));
    hex(file,"before",bytes());
    if(mode==L"save" || mode==L"failed-save"){
        wchar_t path[32768]{};npp(NPPM_GETFULLCURRENTPATH,32768,LPARAM(path));
        HANDLE guard=mode==L"failed-save"?CreateFileW(path,GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr):INVALID_HANDLE_VALUE;
        edit(SCI_APPENDTEXT,1,LPARAM("!"));
        UINT_PTR errorTimer=mode==L"failed-save"?SetTimer(nullptr,0,80,dismiss_error):0;
        auto saved=npp(NPPM_SAVECURRENTFILE);
        if(errorTimer)KillTimer(nullptr,errorTimer);
        if(guard!=INVALID_HANDLE_VALUE)CloseHandle(guard);
        std::fprintf(file,"saved=%lld\nmodified=%lld\nundo=%lld\n",(long long)saved,(long long)edit(SCI_GETMODIFY),(long long)edit(SCI_CANUNDO));
        hex(file,"after",bytes());
    }else if(mode==L"copy" || mode==L"save-as"){
        edit(SCI_APPENDTEXT,1,LPARAM("!"));
        const auto destination=env(L"NOTEX_DOC_XML");
        std::fprintf(file,"saved=%lld\n",(long long)npp(NPPM_SAVECURRENTFILEAS,mode==L"copy",LPARAM(destination.c_str())));
        wchar_t active[32768]{};npp(NPPM_GETFULLCURRENTPATH,32768,LPARAM(active));
        std::fprintf(file,"active_destination=%d\nmodified=%lld\nundo=%lld\n",lstrcmpiW(active,destination.c_str())==0,(long long)edit(SCI_GETMODIFY),(long long)edit(SCI_CANUNDO));hex(file,"after",bytes());
    }else if(mode==L"session-export" || mode==L"session-dirty-export"){
        npp(WM_COMMAND,10002);
        if(mode==L"session-dirty-export")edit(SCI_APPENDTEXT,1,LPARAM("!"));
        edit(SCI_MARKERADD,0,20); // ScintillaEditView.h MARK_BOOKMARK
        const auto xml=env(L"NOTEX_DOC_XML");
        std::fprintf(file,"exported=%lld\n",(long long)npp(NPPM_SAVECURRENTSESSION,0,LPARAM(xml.c_str())));
    }else if(mode==L"session-read"){
        hex(file,"second",bytes(host._scintillaSecondHandle));
        std::fprintf(file,"same_buffer=%d\n",npp(NPPM_GETBUFFERIDFROMPOS,0,0)==npp(NPPM_GETBUFFERIDFROMPOS,0,1));
        std::fprintf(file,"shared=%d\n",edit(SCI_GETDOCPOINTER)==SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0));
        std::fprintf(file,"bookmark=%lld\n",(long long)(edit(SCI_MARKERGET,0)&(1<<20)));
        std::fprintf(file,"reload_prompt=%d\n",reloadPrompt);
    }
    std::fclose(file);
    if(mode==L"warmup"){PostMessageW(host._nppHandle,WM_CLOSE,0,0);return;}
    // Discard only this private test process after recording its state. This
    // avoids shutdown prompts and simulates interruption without touching users.
    ExitProcess(0);
}
static void CALLBACK tick(HWND,UINT,UINT_PTR timer,DWORD){KillTimer(nullptr,timer);run();}
extern "C" BOOL isUnicode(){return TRUE;}
extern "C" void setInfo(NppData data){host=data;if(GetEnvironmentVariableW(L"NOTEX_DOC_STARTUP",nullptr,0))SetTimer(nullptr,0,80,keep_recovery);}
extern "C" const wchar_t* getName(){return L"Document Compatibility Probe";}
extern "C" FuncItem* getFuncsArray(int* count){*count=1;lstrcpyW(command._itemName,L"Document compatibility probe");command._pFunc=run;return &command;}
extern "C" void beNotified(SCNotification* event){if(event->nmhdr.code==NPPN_READY)SetTimer(nullptr,0,75,tick);}
extern "C" LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
