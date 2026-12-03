// In-process acceptance fixture. Only private profiles/files supplied by the
// runner are used; modal actions never leave this test process's GUI thread.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <algorithm>
#include <cstdio>
#include <string>
#include <vector>
#include "PluginInterface.h"

static NppData host{};
static FuncItem command{};
static FILE *logfile{};
static std::wstring mode, destination, response;
static bool legacySeen=false, legacyChecked=false;
static bool overwriteDeclined=false;
static UINT_PTR modalTimer=0;
static unsigned dialogs=0;
static std::vector<HWND> handled;
static std::vector<HWND> observed;
static std::string utf8(const wchar_t *value) {
    int size=WideCharToMultiByte(CP_UTF8,0,value,-1,nullptr,0,nullptr,nullptr);
    std::string result(size,0);WideCharToMultiByte(CP_UTF8,0,value,-1,result.data(),size,nullptr,nullptr);result.pop_back();return result;
}
static std::wstring env(const wchar_t *key) {
    std::vector<wchar_t> data(32768);
    auto n=GetEnvironmentVariableW(key,data.data(),DWORD(data.size()));
    return std::wstring(data.data(),n<data.size()?n:0);
}
static LRESULT npp(UINT m,WPARAM w=0,LPARAM l=0) {return SendMessageW(host._nppHandle,m,w,l);}
static LRESULT sci(UINT m,WPARAM w=0,LPARAM l=0) {return SendMessageW(host._scintillaMainHandle,m,w,l);}
static void check(bool ok,const char *name) {
    std::fprintf(logfile,"%s %s\n",ok?"PASS":"FAIL",name);std::fflush(logfile);
    if(!ok) ExitProcess(90);
}
static std::string text() {
    std::string result(size_t(sci(SCI_GETTEXTLENGTH))+1,0);
    sci(SCI_GETTEXT,result.size(),LPARAM(result.data()));result.pop_back();return result;
}
static std::wstring path() {wchar_t data[32768]{};npp(NPPM_GETFULLCURRENTPATH,32768,LPARAM(data));return data;}
static HWND child(HWND window,int id) {
    struct Search {int id;HWND result;};Search search{id,nullptr};
    EnumChildWindows(window,[](HWND h,LPARAM p)->BOOL {auto &s=*reinterpret_cast<Search*>(p);if(GetDlgCtrlID(h)==s.id){s.result=h;return FALSE;}return TRUE;},LPARAM(&search));
    return search.result;
}
static void CALLBACK modal(HWND,UINT,UINT_PTR,DWORD) {
    EnumThreadWindows(GetCurrentThreadId(),[](HWND window,LPARAM)->BOOL {
        if(window==host._nppHandle || !IsWindowVisible(window) || !IsWindowEnabled(window))return TRUE;
        wchar_t type[80]{},title[256]{};GetClassNameW(window,type,80);GetWindowTextW(window,title,256);
        if(lstrcmpW(type,L"#32770"))return TRUE;
        if(mode.find(L"print")==0 && std::find(observed.begin(),observed.end(),window)==observed.end()) {
            observed.push_back(window);std::fprintf(logfile,"DIALOG %s\n",utf8(title).c_str());
            EnumChildWindows(window,[](HWND h,LPARAM)->BOOL {wchar_t c[80]{},t[200]{};GetClassNameW(h,c,80);GetWindowTextW(h,t,200);if(IsWindowVisible(h))std::fprintf(logfile,"CONTROL %d %s %s\n",GetDlgCtrlID(h),utf8(c).c_str(),utf8(t).c_str());return TRUE;},0);
            std::fflush(logfile);
        }
        if(response==L"cancel") {if(HWND cancel=GetDlgItem(window,IDCANCEL)){PostMessageW(cancel,BM_CLICK,0,0);return TRUE;}if(HWND no=GetDlgItem(window,IDNO)){PostMessageW(no,BM_CLICK,0,0);return TRUE;}}
        HWND filename=child(window,1148);
        if(!filename)EnumChildWindows(window,[](HWND h,LPARAM p)->BOOL {
            wchar_t cls[40]{};GetClassNameW(h,cls,40);
            if(IsWindowVisible(h) && GetDlgCtrlID(h)==1001 && !lstrcmpW(cls,L"Edit")){*reinterpret_cast<HWND*>(p)=h;return FALSE;}return TRUE;
        },LPARAM(&filename));
        if(filename) {
            if(overwriteDeclined){PostMessageW(window,WM_COMMAND,IDCANCEL,0);return TRUE;}
            if(mode.find(L"session-")==0) {
                HWND legacy=nullptr;
                EnumChildWindows(window,[](HWND h,LPARAM p)->BOOL {
                    wchar_t label[256]{};GetWindowTextW(h,label,256);
                    if(wcsstr(label,L"Original 8.4.x XML compatibility")){*reinterpret_cast<HWND*>(p)=h;return FALSE;}return TRUE;
                },LPARAM(&legacy));
                if(legacy) {
                    legacySeen=true;
                    const bool wanted=mode.find(L"legacy")!=std::wstring::npos;
                    legacyChecked=SendMessageW(legacy,BM_GETCHECK,0,0)==BST_CHECKED;
                    if(legacyChecked!=wanted){PostMessageW(legacy,BM_CLICK,0,0);return TRUE;}
                } else return TRUE;
            }
            if(std::find(handled.begin(),handled.end(),window)!=handled.end())return TRUE;
            handled.push_back(window);++dialogs;
            SetWindowTextW(filename,destination.c_str());
            PostMessageW(window,WM_COMMAND,IDOK,0);return TRUE;
        }
        if(mode==L"print-range" && GetDlgItem(window,1058)) {
            auto from=GetDlgItem(window,1152),to=GetDlgItem(window,1153);
            check(from && to,"native print page-range controls");
            SendMessageW(GetDlgItem(window,1058),BM_CLICK,0,0);
            SetWindowTextW(from,L"2");SetWindowTextW(to,L"2");
        }
        if(mode==L"print" || mode==L"print-selection" || mode==L"print-range" || mode==L"page-setup") {if(HWND ok=GetDlgItem(window,IDOK)){PostMessageW(ok,BM_CLICK,0,0);return TRUE;}}
        if(HWND no=GetDlgItem(window,IDNO)) {
            PostMessageW(response==L"no"?no:GetDlgItem(window,IDYES),BM_CLICK,0,0);return TRUE;
        }
        // The Windows overwrite TaskDialog exposes native buttons with ID 0.
        struct Answers {HWND yes{},no{};};Answers answers;
        EnumChildWindows(window,[](HWND h,LPARAM p)->BOOL {
            wchar_t cls[40]{},label[100]{};GetClassNameW(h,cls,40);GetWindowTextW(h,label,100);
            if(lstrcmpW(cls,L"Button"))return TRUE;
            std::wstring text(label);text.erase(std::remove(text.begin(),text.end(),L'&'),text.end());
            auto &a=*reinterpret_cast<Answers*>(p);
            if(text.find(L"Yes")==0 || text.find(L"예")==0)a.yes=h;
            if(text.find(L"No")==0 || text.find(L"아니요")==0)a.no=h;
            return TRUE;
        },LPARAM(&answers));
        if(answers.yes && answers.no) {
            if(response==L"no"){overwriteDeclined=true;PostMessageW(answers.no,BM_CLICK,0,0);}
            else PostMessageW(answers.yes,BM_CLICK,0,0);
            return TRUE;
        }
        // Error confirmations only; no security desktop or elevation is used.
        if(HWND cancel=GetDlgItem(window,IDCANCEL))PostMessageW(cancel,BM_CLICK,0,0);
        else if(HWND ok=GetDlgItem(window,IDOK))PostMessageW(ok,BM_CLICK,0,0);
        return TRUE;
    },0);
}
static void invoke(UINT id) {
    if(env(L"NOTEX_MENU_ORIGINAL")==L"1") {
        check(id==109,"known original comparison command");
        npp(NPPM_MENUCOMMAND,0,41014);return;
    }
    // The compatibility host HWND accepts original command IDs. Internal menu
    // IDs belong to the actual application root containing the editor.
    SendMessageW(GetAncestor(host._scintillaMainHandle,GA_ROOT),WM_COMMAND,id,0);
}
static void run() {
    mode=env(L"NOTEX_MENU_MODE");destination=env(L"NOTEX_MENU_DEST");response=env(L"NOTEX_MENU_RESPONSE");
    logfile=_wfopen(env(L"NOTEX_MENU_LOG").c_str(),L"wb");if(!logfile)ExitProcess(80);
    const auto before=text();const auto original=path();
    auto timer=SetTimer(nullptr,0,70,modal);modalTimer=timer;
    if(mode==L"exit") {
        sci(SCI_APPENDTEXT,1,LPARAM("!"));
        if(response==L"cancel") {
            invoke(104);check(text()==before+"!" && sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"cancel exit retains draft and undo");
        } else {
            std::fprintf(logfile,"PASS complete\n");std::fflush(logfile);
            PostMessageW(GetAncestor(host._scintillaMainHandle,GA_ROOT),WM_COMMAND,104,0);return;
        }
    } else
    if(mode.find(L"session-")==0) {
        npp(NPPM_MENUCOMMAND,0,10002);sci(SCI_MARKERADD,0,20);
        if(mode.find(L"dirty")!=std::wstring::npos)sci(SCI_APPENDTEXT,1,LPARAM("!"));
        invoke(129);check(legacySeen,"session compatibility checkbox exposed");
        check(legacyChecked==(mode.find(L"legacy")!=std::wstring::npos),"session dialect explicitly selected");
        check(GetFileAttributesW(destination.c_str())!=INVALID_FILE_ATTRIBUTES,"session file created");
        check(path()==original,"session export retains source path");
    } else if(mode==L"new") {
        invoke(100);check(text().empty() && !sci(SCI_GETMODIFY),"new clean untitled document");
        invoke(105);check(text()==before && path()==original,"close new returns to source");
    } else if(mode==L"close-others" || mode==L"close-unchanged" || mode==L"close-unpinned" || mode==L"close-above" || mode==L"close-below" || mode==L"close-all-cancel") {
        if(mode==L"close-unpinned")invoke(124);
        else if(mode!=L"close-above" && mode!=L"close-below")sci(SCI_APPENDTEXT,1,LPARAM("!"));
        const auto other=env(L"NOTEX_MENU_OTHER");check(npp(NPPM_DOOPEN,0,LPARAM(other.c_str()))!=0,"open close-policy peer");
        if(mode==L"close-below")npp(NPPM_DOOPEN,0,LPARAM(original.c_str()));
        if(mode==L"close-all-cancel")sci(SCI_APPENDTEXT,1,LPARAM("!"));
        invoke(mode==L"close-others"?111:mode==L"close-unchanged"?122:mode==L"close-unpinned"?123:mode==L"close-above"?120:mode==L"close-below"?121:110);
        if(response==L"cancel")check(npp(NPPM_GETNBOPENFILES,0,ALL_OPEN_FILES)==2,"cancelled multiple close retains both documents");
        else {
            check(npp(NPPM_GETNBOPENFILES,0,ALL_OPEN_FILES)==1,"close policy leaves one document");
            if(mode==L"close-unchanged")check(text()==before+"!" && sci(SCI_GETMODIFY),"close unchanged keeps draft");
            if(mode==L"close-unpinned")check(text()==before && path()==original,"close unpinned keeps pinned file");
        }
    } else if(mode==L"rename") {
        npp(NPPM_MENUCOMMAND,0,10002);sci(SCI_APPENDTEXT,1,LPARAM("!"));auto doc=sci(SCI_GETDOCPOINTER);
        invoke(114);
        check(sci(SCI_GETDOCPOINTER)==doc && sci(SCI_CANUNDO) && sci(SCI_GETMODIFY),"rename retains dirty document and undo");
        check(SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0)==doc,"rename retains cloned buffer");
        std::fprintf(logfile,"active_destination=%d\n",path()==destination);
    } else if(mode==L"recycle") {
        npp(NPPM_MENUCOMMAND,0,10002);sci(SCI_APPENDTEXT,1,LPARAM("!"));
        invoke(115);std::fprintf(logfile,"source_exists=%d\n",GetFileAttributesW(original.c_str())!=INVALID_FILE_ATTRIBUTES);
        if(response==L"no" || response==L"cancel")check(text()==before+"!" && sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"cancel recycle retains draft and undo");
        else check(text().empty(),"recycle removes both cloned views");
    } else if(mode==L"recent") {
        invoke(105);invoke(42040);check(npp(NPPM_GETNBOPENFILES,0,ALL_OPEN_FILES)>=2,"open all recent files");
        invoke(110);invoke(112);check(!text().empty() && !path().empty(),"reopen closed tab");invoke(42041);
    } else if(mode==L"save" || mode==L"save-locked" || mode==L"save-readonly") {
        sci(SCI_APPENDTEXT,1,LPARAM("!"));
        auto guard=mode==L"save-locked"?CreateFileW(original.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr):INVALID_HANDLE_VALUE;
        invoke(102);if(guard!=INVALID_HANDLE_VALUE)CloseHandle(guard);
        if(mode==L"save-locked")check(text()==before+"!" && sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"failed save retains draft and undo");
        else if(mode==L"save-readonly")check(text()==before && !sci(SCI_GETMODIFY),"read-only menu save cannot modify source");
        else check(text()==before+"!" && !sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"menu save retains undo and commits dirty state");
    } else if(mode==L"close-dirty") {
        sci(SCI_APPENDTEXT,1,LPARAM("!"));invoke(105);
        if(response==L"cancel")check(text()==before+"!" && sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"cancel close retains draft");
        else check(text().empty(),"confirmed dirty close creates clean placeholder");
    } else if(mode==L"save-all") {
        sci(SCI_APPENDTEXT,1,LPARAM("!"));
        const auto other=env(L"NOTEX_MENU_OTHER");check(npp(NPPM_DOOPEN,0,LPARAM(other.c_str()))!=0,"open second save-all file");
        sci(SCI_APPENDTEXT,1,LPARAM("!"));invoke(106);
        check(!sci(SCI_GETMODIFY),"save all clears active dirty state");
    } else if(mode==L"save-as" || mode==L"save-copy" || mode==L"open" || mode==L"load-session") {
        if(mode!=L"open" && mode!=L"load-session")sci(SCI_APPENDTEXT,1,LPARAM("!"));
        invoke(mode==L"save-as"?103:mode==L"save-copy"?113:mode==L"open"?101:128);
        std::fprintf(logfile,"active_destination=%d\nmodified=%lld\n",path()==destination,(long long)sci(SCI_GETMODIFY));
        if(mode==L"load-session")check(sci(SCI_GETDOCPOINTER)==SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0),"menu load session restores cloned view");
    } else if(mode==L"reload") {
        npp(NPPM_MENUCOMMAND,0,10002);
        sci(SCI_APPENDTEXT,1,LPARAM("!"));invoke(109);
        check(text()==(response==L"accept"?before:before+"!"),"reload confirmation outcome");
        check(sci(SCI_GETDOCPOINTER)==SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0),"reload retains shared document");
        if(response!=L"accept")check(sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"declined reload retains dirty state and undo");
    } else if(mode==L"print" || mode==L"print-range" || mode==L"print-now" || mode==L"print-selection" || mode==L"page-setup") {
        sci(SCI_SETSEL,0,mode==L"print-selection"?6:0);const auto start=sci(SCI_GETSELECTIONSTART),end=sci(SCI_GETSELECTIONEND),undo=sci(SCI_CANUNDO);
        invoke(mode==L"print" || mode==L"print-range"?125:mode==L"print-now"?127:mode==L"page-setup"?126:130);
        check(text()==before && sci(SCI_GETSELECTIONSTART)==start && sci(SCI_GETSELECTIONEND)==end && sci(SCI_CANUNDO)==undo,"printing preserves text selection and undo");
    } else {check(false,"known fixture mode");}
    KillTimer(nullptr,timer);
    std::fprintf(logfile,"after=");for(unsigned char c:text())std::fprintf(logfile,"%02x",c);
    std::fprintf(logfile,"\nactive_path_utf16=");for(wchar_t c:path())std::fprintf(logfile,"%04x",unsigned(c));
    std::fprintf(logfile,"\ndialogs=%u\nPASS complete\n",dialogs);std::fclose(logfile);ExitProcess(0);
}
static void CALLBACK ready(HWND,UINT,UINT_PTR timer,DWORD) {KillTimer(nullptr,timer);run();}
extern "C" BOOL isUnicode(){return TRUE;}
extern "C" void setInfo(NppData data){host=data;}
extern "C" const wchar_t* getName(){return L"File Menu Acceptance Probe";}
extern "C" FuncItem* getFuncsArray(int* count){*count=1;lstrcpyW(command._itemName,L"Private file menu probe");command._pFunc=run;return &command;}
extern "C" void beNotified(SCNotification* event){
    if(event->nmhdr.code==NPPN_READY)SetTimer(nullptr,0,80,ready);
    if(event->nmhdr.code==NPPN_SHUTDOWN && mode==L"exit") {
        if(modalTimer)KillTimer(nullptr,modalTimer);
        if(logfile){std::fprintf(logfile,"PASS shutdown\n");std::fclose(logfile);logfile=nullptr;}
    }
}
extern "C" LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
