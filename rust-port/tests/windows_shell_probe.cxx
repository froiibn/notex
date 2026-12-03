// Private, original-header Win64 acceptance plugin. Never distributed.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ole2.h>
#include <shellapi.h>
#include <cstdio>
#include <string>
#include <vector>
#include <stdexcept>
#include "PluginInterface.h"
static NppData host{};
static FuncItem item{};
static FILE *logFile{};
static unsigned checks{}, darkNotices{};
static bool legacy{};
static std::wstring env(const wchar_t *key) {
    wchar_t value[32768]{};GetEnvironmentVariableW(key,value,32768);return value;
}
static LRESULT npp(UINT msg,WPARAM w=0,LPARAM l=0){return SendMessageW(host._nppHandle,msg,w,l);}
static LRESULT sci(UINT msg,WPARAM w=0,LPARAM l=0){return SendMessageW(host._scintillaMainHandle,msg,w,l);}
static void pump(){const auto end=GetTickCount64()+70;MSG msg{};do{while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){TranslateMessage(&msg);DispatchMessageW(&msg);}Sleep(2);}while(GetTickCount64()<end);}
static void check(bool ok,const char *name){fprintf(logFile,"%s %s\n",ok?"PASS":"FAIL",name);fflush(logFile);if(!ok)throw std::runtime_error(name);++checks;}
static void command(unsigned id){npp(NPPM_MENUCOMMAND,0,id);pump();}
static std::string text(){std::string data(size_t(sci(SCI_GETLENGTH))+1,0);sci(SCI_GETTEXT,data.size(),LPARAM(data.data()));data.pop_back();return data;}
static void result(const char *name,const std::string &data){fprintf(logFile,"RESULT %s=",name);for(unsigned char ch:data)fprintf(logFile,"%02x",ch);fputc('\n',logFile);}
static RECT rect(){RECT value{};GetWindowRect(host._nppHandle,&value);return value;}
static bool equal(RECT a,RECT b){return EqualRect(&a,&b)!=FALSE;}
static bool top(){return (GetWindowLongPtrW(host._nppHandle,GWL_EXSTYLE)&WS_EX_TOPMOST)!=0;}
static MONITORINFO monitor(){MONITORINFO info{sizeof(info)};GetMonitorInfoW(MonitorFromWindow(host._nppHandle,MONITOR_DEFAULTTONEAREST),&info);return info;}
static bool covers_monitor(){auto r=rect(),m=monitor().rcMonitor;return r.left<=m.left && r.top<=m.top && r.right>=m.right && r.bottom>=m.bottom;}
static void monitors_test(){
    std::vector<RECT> monitors;
    EnumDisplayMonitors(nullptr,nullptr,[](HMONITOR handle,HDC,LPRECT,LPARAM data)->BOOL{MONITORINFO info{sizeof(info)};if(GetMonitorInfoW(handle,&info))reinterpret_cast<std::vector<RECT>*>(data)->push_back(info.rcWork);return TRUE;},LPARAM(&monitors));
    fprintf(logFile,"ENV active-monitors=%zu\n",monitors.size());
    auto before=rect();
    for(auto work:monitors){
        ShowWindow(host._nppHandle,SW_RESTORE);SetWindowPos(host._nppHandle,nullptr,work.left+30,work.top+30,700,500,SWP_NOZORDER);pump();auto normal=rect();
        fprintf(logFile,"ENV monitor-work=%ld,%ld,%ld,%ld dpi=%u\n",work.left,work.top,work.right,work.bottom,GetDpiForWindow(host._nppHandle));
        command(44032);check(covers_monitor(),"full screen on connected monitor");command(44032);check(equal(rect(),normal),"connected monitor restores bounds");
        ShowWindow(host._nppHandle,SW_MAXIMIZE);pump();RECT client{};GetClientRect(host._nppHandle,&client);POINT pt{};ClientToScreen(host._nppHandle,&pt);
        check(pt.y>=work.top && pt.y+client.bottom<=work.bottom,"connected monitor taskbar excluded");ShowWindow(host._nppHandle,SW_RESTORE);pump();
    }
    SetWindowPos(host._nppHandle,nullptr,before.left,before.top,before.right-before.left,before.bottom-before.top,SWP_NOZORDER);pump();
    HIGHCONTRASTW hc{sizeof(hc)};SystemParametersInfoW(SPI_GETHIGHCONTRAST,sizeof(hc),&hc,0);
    fprintf(logFile,"ENV high-contrast=%d keyboard-layouts=%d\n",(hc.dwFlags&HCF_HIGHCONTRASTON)!=0,GetKeyboardLayoutList(0,nullptr));
}
static void windows_test(){
    ShowWindow(host._nppHandle,SW_RESTORE);SetWindowPos(host._nppHandle,HWND_NOTOPMOST,120,100,960,680,0);pump();
    const auto normal=rect();const auto style=GetWindowLongPtrW(host._nppHandle,GWL_STYLE);
    check(!top(),"normal not topmost");command(44034);check(top(),"always on top on");command(44034);check(!top(),"always on top off");
    command(44032);check(covers_monitor(),"full screen covers monitor");command(44032);
    check(equal(rect(),normal) && !IsZoomed(host._nppHandle),"full screen restores normal bounds");
    command(44009);check(top(),"Post-It topmost");check((GetWindowLongPtrW(host._nppHandle,GWL_STYLE)&WS_POPUP)!=0,"Post-It popup");
    command(44009);check(!top() && equal(rect(),normal),"Post-It restores bounds and topmost");
    check(GetWindowLongPtrW(host._nppHandle,GWL_STYLE)==style,"Post-It restores style");
    command(44034);command(44009);command(44009);check(top(),"Post-It retains prior topmost");command(44034);
    command(44032);command(44009);check(top() && covers_monitor(),"combined full screen and Post-It");
    command(44032);command(44009);check(equal(rect(),normal) && !top(),"combined modes restore");
    command(44011);check(top() && covers_monitor(),"distraction free covers monitor");
    auto distracted=rect();command(44009);command(44032);check(equal(rect(),distracted),"other special toggles blocked in distraction mode");
    command(44011);check(equal(rect(),normal) && !top(),"distraction mode restores");
    ShowWindow(host._nppHandle,SW_MAXIMIZE);pump();check(IsZoomed(host._nppHandle),"maximized flag");
    RECT client{};GetClientRect(host._nppHandle,&client);POINT origin{};ClientToScreen(host._nppHandle,&origin);auto work=monitor().rcWork;
    check(origin.y>=work.top && origin.y+client.bottom<=work.bottom,"maximized client excludes taskbar");
    command(44032);check(covers_monitor(),"maximized to full screen");command(44032);check(IsZoomed(host._nppHandle),"full screen restores maximized state");
    ShowWindow(host._nppHandle,SW_RESTORE);pump();check(equal(rect(),normal),"restore maximized keeps normal bounds");
    for(auto pair: {std::pair<UINT,UINT>{NPPM_HIDETOOLBAR,NPPM_ISTOOLBARHIDDEN},{NPPM_HIDESTATUSBAR,NPPM_ISSTATUSBARHIDDEN},{NPPM_HIDEMENU,NPPM_ISMENUHIDDEN},{NPPM_HIDETABBAR,NPPM_ISTABBARHIDDEN}}){
        const auto hidden=npp(pair.second);npp(pair.first,0,1);check(npp(pair.second)==1,"bar hide query");npp(pair.first,0,0);check(npp(pair.second)==0,"bar show query");npp(pair.first,0,hidden);
    }
    monitors_test();check(text()=="seed\n", "window modes preserve document");
}
static void tray_restore(){
    if(legacy)npp(WM_USER+54,0,WM_LBUTTONUP);
    else npp(WM_APP+4,0,MAKELPARAM(0x400,1)); // NOTIFYICON_VERSION_4 NIN_SELECT
    pump();check(IsWindowVisible(host._nppHandle)!=FALSE,"tray restores visible window");
}
static void tray_icon_present(){
    if(!legacy){NOTIFYICONIDENTIFIER icon{sizeof(icon)};icon.hWnd=host._nppHandle;icon.uID=1;RECT bounds{};
        check(SUCCEEDED(Shell_NotifyIconGetRect(&icon,&bounds)),"actual shell notification icon registered");}
}
static void tray_test(){
    const auto mode=std::stoi(env(L"NOTEX_SHELL_TRAY"));
    npp(WM_SYSCOMMAND,SC_MINIMIZE);pump();
    const bool hide=mode==1||mode==3;
    check((IsWindowVisible(host._nppHandle)==FALSE)==hide,"configured minimize behavior");
    if(hide){tray_icon_present();tray_restore();npp(WM_SYSCOMMAND,SC_MINIMIZE);pump();
        npp(RegisterWindowMessageW(L"TaskbarCreated"));pump();check(!IsWindowVisible(host._nppHandle),"shell recovery message keeps tray state");tray_icon_present();tray_restore();}
    else {check(IsIconic(host._nppHandle)!=FALSE,"ordinary minimize is iconic");ShowWindow(host._nppHandle,SW_RESTORE);pump();}
    if(mode==2||mode==3){npp(WM_SYSCOMMAND,SC_CLOSE);pump();check(IsWindow(host._nppHandle) && !IsWindowVisible(host._nppHandle),"configured close hides to tray");tray_restore();}
    check(text()=="seed\n", "tray retains document");
}
struct ClipEntry{UINT format;HANDLE data;};
static void free_clip(ClipEntry entry){
    if(entry.format==CF_BITMAP || entry.format==CF_PALETTE)DeleteObject(entry.data);
    else if(entry.format==CF_ENHMETAFILE)DeleteEnhMetaFile(HENHMETAFILE(entry.data));
    else if(entry.format==CF_METAFILEPICT){auto p=static_cast<METAFILEPICT*>(GlobalLock(entry.data));if(p){DeleteMetaFile(p->hMF);GlobalUnlock(entry.data);}GlobalFree(entry.data);}
    else GlobalFree(entry.data);
}
struct ClipboardBackup{
    std::vector<ClipEntry> entries;
    bool touched{};
    ClipboardBackup(){
        check(OpenClipboard(host._nppHandle)!=FALSE,"clipboard available for backup");
        bool ok=true;UINT format=0;
        while((format=EnumClipboardFormats(format))!=0){
            if(format>=CF_PRIVATEFIRST && format<=CF_PRIVATELAST){ok=false;break;}
            auto original=GetClipboardData(format);auto copy=original?OleDuplicateData(original,format,GMEM_MOVEABLE):nullptr;
            if(!copy){ok=false;break;}entries.push_back({format,copy});
        }
        CloseClipboard();
        if(!ok){for(auto entry:entries)free_clip(entry);entries.clear();throw std::runtime_error("clipboard cannot be backed up losslessly; test skipped before modifying clipboard");}
    }
    ~ClipboardBackup(){for(auto entry:entries)free_clip(entry);}
    bool restore(){
        if(!touched)return true;
        DWORD ownerProcess{};GetWindowThreadProcessId(GetClipboardOwner(),&ownerProcess);
        if(ownerProcess && ownerProcess!=GetCurrentProcessId())return false; // Do not overwrite a concurrent user copy.
        bool opened=false;for(int i=0;i<30 && !(opened=OpenClipboard(host._nppHandle)!=FALSE);++i)Sleep(10);
        if(!opened)return false;
        bool ok=EmptyClipboard()!=FALSE;for(auto &entry:entries){if(SetClipboardData(entry.format,entry.data))entry.data=nullptr;else ok=false;}
        CloseClipboard();touched=false;return ok;
    }
};
static void clipboard_test(){
    ClipboardBackup backup;
    try {
        backup.touched=true;
        const std::string unicode=u8"한글 🦀 café\nsecond";
        sci(SCI_SETREADONLY,0);sci(SCI_SETCODEPAGE,65001);sci(SCI_SETEOLMODE,SC_EOL_LF);sci(SCI_SETTEXT,0,LPARAM(unicode.c_str()));
        sci(SCI_SETSEL,0,unicode.size());SetFocus(host._scintillaMainHandle);command(42002);
        check(IsClipboardFormatAvailable(CF_UNICODETEXT),"Unicode clipboard format");sci(SCI_SETTEXT,0,LPARAM(""));command(42005);
        check(text()==unicode,"Unicode menu copy paste");result("unicode",text());sci(SCI_UNDO);check(text().empty(),"paste single undo");
        sci(SCI_SETTEXT,0,LPARAM("alpha beta"));sci(SCI_SETSEL,6,10);command(42001);check(text()=="alpha ","cut selection");sci(SCI_UNDO);check(text()=="alpha beta","cut undo");
        sci(SCI_SETREADONLY,1);command(42005);check(text()=="alpha beta","read-only paste preserves text");sci(SCI_SETREADONLY,0);
        sci(SCI_SETTEXT,0,LPARAM("one\ntwo\n"));sci(SCI_SETSEL,4,4);sci(SCI_COPYALLOWLINE);sci(SCI_SETTEXT,0,LPARAM("abc\ndef\n"));sci(SCI_GOTOPOS,2);command(42005);result("line-paste",text());sci(SCI_UNDO);check(text()=="abc\ndef\n","line paste single undo");
        sci(SCI_SETTEXT,0,LPARAM("ab12\ncd34\n"));sci(SCI_SETSELECTIONMODE,SC_SEL_RECTANGLE);sci(SCI_SETRECTANGULARSELECTIONANCHOR,2);sci(SCI_SETRECTANGULARSELECTIONCARET,9);command(42002);
        sci(SCI_SETSELECTIONMODE,SC_SEL_STREAM);sci(SCI_SETTEXT,0,LPARAM("xxxx\nyyyy\n"));sci(SCI_GOTOPOS,1);command(42005);result("rectangle-paste",text());sci(SCI_UNDO);check(text()=="xxxx\nyyyy\n","rectangle paste single undo");
        const char binary[]={'a',0,'b'};sci(SCI_CLEARALL);sci(SCI_ADDTEXT,3,LPARAM(binary));sci(SCI_SETSEL,0,3);command(42048);sci(SCI_CLEARALL);command(42050);
        check(text()==std::string(binary,3),"binary clipboard keeps NUL");result("binary",text());
        if(!legacy){
        HWND input=CreateWindowExW(0,L"EDIT",L"focus text",WS_CHILD|WS_VISIBLE|ES_AUTOHSCROLL,10,10,150,24,host._nppHandle,nullptr,GetModuleHandleW(nullptr),nullptr);
        check(input!=nullptr,"private input created");SetFocus(input);SendMessageW(input,EM_SETSEL,0,-1);command(42002);SendMessageW(input,WM_SETTEXT,0,LPARAM(L""));SetFocus(input);command(42005);
        wchar_t value[40]{};GetWindowTextW(input,value,40);check(std::wstring(value)==L"focus text","menu clipboard follows input focus");check(text()==std::string(binary,3),"input paste does not edit document");DestroyWindow(input);SetFocus(host._scintillaMainHandle);
        }
        check(backup.restore(),"original clipboard formats restored");
    }catch(...){bool restored=backup.restore();fprintf(logFile,"clipboard restored after failure=%d\n",restored);throw;}
}
static void theme_test(){
    auto before=text();sci(SCI_APPENDTEXT,1,LPARAM("!"));const auto modified=text();const auto buffer=npp(NPPM_GETCURRENTBUFFERID);
    const auto initial=npp(NPPM_ISDARKMODEENABLED);
    for(auto msg:{WM_THEMECHANGED,WM_SYSCOLORCHANGE,WM_SETTINGCHANGE}){npp(msg);pump();check(npp(NPPM_ISDARKMODEENABLED)==initial,"system refresh preserves explicit appearance");check(text()==modified && npp(NPPM_GETCURRENTBUFFERID)==buffer,"theme refresh preserves buffer and text");}
    if(!legacy){for(int mode:{9106,9107,9108,9106,9107}){npp(WM_COMMAND,mode);pump();if(mode!=9108)check(npp(NPPM_ISDARKMODEENABLED)==(mode==9107),"live explicit theme mode");check(text()==modified,"live theme preserves text");}check(darkNotices>=3,"theme change plugin notifications");}
    sci(SCI_UNDO);check(text()==before,"theme changes preserve Undo");
    fprintf(logFile,"RESULT initial-dark=%lld\n",static_cast<long long>(initial));
}
static void run(){
    logFile=_wfopen(env(L"NOTEX_SHELL_LOG").c_str(),L"wb");if(!logFile)ExitProcess(80);legacy=env(L"NOTEX_SHELL_REFERENCE")==L"1";
    if(env(L"NOTEX_SHELL_MODE")==L"profile"){fprintf(logFile,"PASS complete profile\n");fclose(logFile);PostMessageW(host._nppHandle,WM_CLOSE,0,0);return;}
    int exitCode=0;
    try {auto mode=env(L"NOTEX_SHELL_MODE");if(mode==L"windows")windows_test();else if(mode==L"tray")tray_test();else if(mode==L"clipboard")clipboard_test();else if(mode==L"theme")theme_test();else check(false,"unknown fixture mode");fprintf(logFile,"PASS complete checks=%u\n",checks);}
    catch(const std::exception &error){fprintf(logFile,"ERROR %s\n",error.what());exitCode=91;}
    fflush(logFile);fclose(logFile);ExitProcess(exitCode);
}
extern "C" BOOL isUnicode(){return TRUE;}
extern "C" const wchar_t *getName(){return L"Private Windows shell acceptance";}
extern "C" void setInfo(NppData value){host=value;}
extern "C" FuncItem *getFuncsArray(int *count){*count=1;wcscpy_s(item._itemName,L"Run private shell acceptance");item._pFunc=run;return &item;}
extern "C" LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
extern "C" void beNotified(SCNotification *event){if(event->nmhdr.code==NPPN_READY)PostMessageW(host._nppHandle,WM_COMMAND,item._cmdID,0);if(event->nmhdr.code==NPPN_DARKMODECHANGED)++darkNotices;}
