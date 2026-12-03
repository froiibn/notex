#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <algorithm>
#include <cstdio>
#include <cstring>
#include <cwctype>
#include <string>
#include <vector>
#include "PluginInterface.h"
#include "ILexer.h"

static NppData host{};static FuncItem command{};static FILE *report{};
static bool armed=false,nested=false,stable=true;static int calls=0,modified=0,beforeInsert=0,langEvents=0;
static int startupErrors=0,externalEvents=0;
static std::wstring mode,destination;
static HWND referenceView=nullptr;
static std::wstring env(const wchar_t *key){wchar_t value[32768]{};auto n=GetEnvironmentVariableW(key,value,32768);return {value,n<32768?n:0};}
static LRESULT npp(UINT m,WPARAM w=0,LPARAM l=0){return SendMessageW(host._nppHandle,m,w,l);}
static LRESULT sci(UINT m,WPARAM w=0,LPARAM l=0){return SendMessageW(referenceView?referenceView:host._scintillaMainHandle,m,w,l);}
static void check(bool ok,const char *label){std::fprintf(report,"%s %s\n",ok?"PASS":"FAIL",label);std::fflush(report);if(!ok)ExitProcess(91);}
static std::string text(){std::string s(size_t(sci(SCI_GETTEXTLENGTH))+1,0);sci(SCI_GETTEXT,s.size(),LPARAM(s.data()));s.pop_back();return s;}
static void set(const char *s){sci(SCI_SETTEXT,0,LPARAM(s));sci(SCI_SETSEL,0,sci(SCI_GETTEXTLENGTH));}
static void hex(const char *label,const std::string &s){std::fprintf(report,"%s=",label);for(unsigned char c:s)std::fprintf(report,"%02x",c);std::fputc('\n',report);}
static void snapshot(const char *stage){
    sci(SCI_COLOURISE,0,-1);auto data=text();std::fprintf(report,"%s.styles=",stage);
    for(size_t i=0;i<data.size();++i)std::fprintf(report,"%02x",unsigned(sci(2038,i)));
    std::fprintf(report,"\n%s.folds=",stage);for(int i=0;i<sci(SCI_GETLINECOUNT);++i)std::fprintf(report,"%llx,",(long long)sci(SCI_GETFOLDLEVEL,i));
    std::fprintf(report,"\n%s.states=",stage);for(int i=0;i<sci(SCI_GETLINECOUNT);++i)std::fprintf(report,"%llx,",(long long)sci(SCI_GETLINESTATE,i));std::fputc('\n',report);
}
static UINT find(HMENU menu,const std::wstring &needle){
    if(!menu)return 0;
    for(int i=0;i<GetMenuItemCount(menu);++i){
        if(auto sub=GetSubMenu(menu,i))if(auto id=find(sub,needle))return id;
        wchar_t raw[256]{};GetMenuStringW(menu,i,raw,256,MF_BYPOSITION);std::wstring label;
        for(auto c:std::wstring(raw)){if(c==L'\t')break;if(c!=L'&')label.push_back(towlower(c));}
        if(label==needle)return GetMenuItemID(menu,i);
    }return 0;
}
static UINT action(const wchar_t *name){auto id=find(HMENU(npp(NPPM_GETMENUHANDLE,NPPMAINMENU)),name);check(id!=0,"real plugin menu command present");return id;}
static void properties(){
    auto mode=env(L"NOTEX_LANGUAGE_CASE");
    const char *words[]={"html head body div script style p span class id type language","if else for while return var function let const document window","dim rem then end sub function","def class if else print return True","echo function return if else class const","DOCTYPE ELEMENT ATTLIST ENTITY"};
    if(mode.find(L"html")==0 || mode.find(L"xml")==0 || mode==L"php") {
        for(size_t i=0;i<6;++i)sci(SCI_SETKEYWORDS,i,LPARAM(words[i]));
        sci(SCI_SETPROPERTY,WPARAM("asp.default.language"),LPARAM("2"));
    }
    if(mode==L"cpp" || mode==L"javascript" || mode==L"typescript")sci(SCI_SETKEYWORDS,0,LPARAM("if else return int void class struct const interface let var function string"));
    if(mode==L"python"){sci(SCI_SETKEYWORDS,0,LPARAM("def return class if else for while True False None"));sci(SCI_SETKEYWORDS,1,LPARAM("print str int"));}
    if(mode==L"sql")sci(SCI_SETKEYWORDS,0,LPARAM("select from where count group order by"));
    if(mode==L"json")sci(SCI_SETKEYWORDS,0,LPARAM("true false null"));
    if(mode==L"scss"){sci(SCI_SETKEYWORDS,0,LPARAM("color background font margin padding"));sci(SCI_SETKEYWORDS,1,LPARAM("hover active focus"));}
    if(mode==L"scss")sci(SCI_SETPROPERTY,WPARAM("lexer.css.scss.language"),LPARAM("1"));
    sci(SCI_SETPROPERTY,WPARAM("fold.compact"),LPARAM("0"));
    for(auto key:{"fold","fold.html","fold.hypertext.comment","fold.preprocessor"})sci(SCI_SETPROPERTY,WPARAM(key),LPARAM("1"));
    if(mode==L"xml-enabled")sci(SCI_SETPROPERTY,WPARAM("lexer.xml.allow.scripts"),LPARAM("1"));
    if(mode==L"xml-disabled")sci(SCI_SETPROPERTY,WPARAM("lexer.xml.allow.scripts"),LPARAM("0"));
    if(mode==L"html-django")sci(SCI_SETPROPERTY,WPARAM("lexer.html.django"),LPARAM("1"));
    if(mode==L"html-mako")sci(SCI_SETPROPERTY,WPARAM("lexer.html.mako"),LPARAM("1"));
    if(mode==L"cpp")sci(SCI_SETPROPERTY,WPARAM("lexer.cpp.track.preprocessor"),LPARAM("1"));
}
static void CALLBACK save_dialog(HWND,UINT,UINT_PTR,DWORD){
    EnumThreadWindows(GetCurrentThreadId(),[](HWND w,LPARAM)->BOOL {
        wchar_t cls[40]{};GetClassNameW(w,cls,40);if(!IsWindowVisible(w)||wcscmp(cls,L"#32770"))return TRUE;
        HWND input=nullptr;EnumChildWindows(w,[](HWND h,LPARAM p)->BOOL{wchar_t c[40]{};GetClassNameW(h,c,40);if(IsWindowVisible(h)&&!wcscmp(c,L"Edit")){*reinterpret_cast<HWND*>(p)=h;return FALSE;}return TRUE;},LPARAM(&input));
        if(input){SetWindowTextW(input,destination.c_str());PostMessageW(w,WM_COMMAND,IDOK,0);}return TRUE;
    },0);
}
static void CALLBACK dismiss_loader_error(HWND,UINT,UINT_PTR,DWORD){
    EnumThreadWindows(GetCurrentThreadId(),[](HWND w,LPARAM)->BOOL {
        wchar_t cls[40]{};GetClassNameW(w,cls,40);
        if(IsWindowVisible(w)&&!wcscmp(cls,L"#32770"))if(auto ok=GetDlgItem(w,IDOK)){++startupErrors;PostMessageW(ok,BM_CLICK,0,0);}
        return TRUE;
    },0);
}
static void run(){
    report=_wfopen(env(L"NOTEX_COMPAT_LOG").c_str(),L"wb");if(!report)ExitProcess(80);
    mode=env(L"NOTEX_COMPAT_MODE");
    if(mode==L"language"){
        if(env(L"NOTEX_LANGUAGE_CASE")==L"scss")check(npp(NPPM_SETBUFFERLANGTYPE,npp(NPPM_GETCURRENTBUFFERID),L_CSS),"CSS selection for SCSS configuration");
        npp(NPPM_MENUCOMMAND,0,10002);properties();const auto original=text();snapshot("open");
        check(sci(SCI_GETDOCPOINTER)==SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0),"shared language document");
        sci(SCI_INSERTTEXT,0,LPARAM(" "));sci(SCI_COLOURISE,0,-1);snapshot("edit");sci(SCI_UNDO);check(text()==original,"language undo bytes");snapshot("undo");
        if(auto module=GetModuleHandleW(L"NativeReference.dll")) {
            std::vector<std::pair<std::string,std::string>> settings;
            std::string keys(size_t(sci(SCI_PROPERTYNAMES))+1,0);sci(SCI_PROPERTYNAMES,0,LPARAM(keys.data()));
            for(size_t at=0;at<keys.size() && keys[at];){auto end=keys.find('\n',at);if(end==std::string::npos)end=keys.size()-1;auto key=keys.substr(at,end-at);at=end+1;
                auto length=sci(SCI_GETPROPERTY,WPARAM(key.c_str()));if(length>0){std::string value(size_t(length)+1,0);sci(SCI_GETPROPERTY,WPARAM(key.c_str()),LPARAM(value.data()));value.pop_back();settings.emplace_back(key,value);}}
            using Factory=Scintilla::ILexer5*(__cdecl*)(const char*);
            auto factory=reinterpret_cast<Factory>(GetProcAddress(module,"CreateReferenceLexer"));
            char name[128]{};sci(SCI_GETLEXERLANGUAGE,0,LPARAM(name));
            if(auto lexer=factory(name)) {
                referenceView=HWND(npp(NPPM_CREATESCINTILLAHANDLE,0,LPARAM(GetAncestor(host._scintillaMainHandle,GA_ROOT))));
                check(referenceView!=nullptr,"native reference private editor");
                sci(SCI_SETCODEPAGE,65001);sci(SCI_SETILEXER,0,LPARAM(lexer));sci(SCI_SETTEXT,0,LPARAM(original.c_str()));sci(SCI_EMPTYUNDOBUFFER);
                for(auto &setting:settings)sci(SCI_SETPROPERTY,WPARAM(setting.first.c_str()),LPARAM(setting.second.c_str()));
                properties();snapshot("reference-open");sci(SCI_INSERTTEXT,0,LPARAM(" "));snapshot("reference-edit");sci(SCI_UNDO);snapshot("reference-undo");
                sci(SCI_SETILEXER,0,0);
                auto window=referenceView;referenceView=nullptr;
                check(npp(NPPM_DESTROYSCINTILLAHANDLE_DEPRECATED,0,LPARAM(window)) && IsWindow(window),"deprecated destroy retains private editor until shutdown");
            }
        }
    }else if(mode==L"api" || mode==L"notices"){
        if(mode==L"api") {
        CommunicationInfo info{};info.internalMsg=7;info.srcModuleName=L"CompatProbe.dll";int value=0;info.info=&value;
        check(!npp(NPPM_MSGTOPLUGIN,WPARAM(L"CompatProbe.dll"),0)&&calls==0,"null relay rejected before callback");
        check(!npp(NPPM_MSGTOPLUGIN,WPARAM(L"missing.dll"),LPARAM(&info))&&value==0,"unknown peer leaves payload unchanged");
        check(npp(NPPM_MSGTOPLUGIN,WPARAM(L"compatprobe.DLL"),LPARAM(&info))&&value==77&&calls==1,"peer payload and reentrant query");
        check(!npp(NPPM_CREATELEXER,0,0)&&!npp(NPPM_CREATELEXER,0,LPARAM(L"missing lexer")),"lexer query failures");
        auto lexer=reinterpret_cast<Scintilla::ILexer5*>(npp(NPPM_CREATELEXER,0,LPARAM(L"python")));
        check(lexer && lexer->Version()>=Scintilla::lvRelease5,"builtin ILexer5 pointer");lexer->Release();
        }
        if(env(L"NOTEX_COMPAT_REFERENCE")==L"1") {
            // 8.4.6 predates this host API. Compare the native notifications
            // with the same Scintilla flags, rather than claiming API support.
            sci(SCI_SETMODEVENTMASK,sci(SCI_GETMODEVENTMASK)|SC_MOD_BEFOREINSERT|SC_MOD_BEFOREDELETE);
        } else check(npp(NPPM_ADDSCNMODIFIEDFLAGS,0,SC_MOD_BEFOREINSERT|SC_MOD_BEFOREDELETE),"add modified flags");
        check((sci(SCI_GETMODEVENTMASK)&SC_MOD_BEFOREINSERT)!=0,"modified flags reach editor");
        set("seed");npp(NPPM_MENUCOMMAND,0,10002);armed=true;const char payload[]={'A',0,'B','C'};sci(SCI_APPENDTEXT,4,LPARAM(payload));armed=false;
        check(modified>0 && beforeInsert>0 && nested && stable,"notification text and nested edits");
        hex("nested-result",text());
        check(text()==std::string("seedA\0BC",8),"nested mutation is rejected without corrupting NUL payload");
    }else if(mode==L"mime"){
        set("hello");npp(WM_COMMAND,action(L"base64 encode"));const auto encoded=text();hex("base64-result",encoded);check(encoded=="aGVsbG8=" || encoded=="aGVsbG8","real Base64 encode");
        sci(SCI_SETSEL,0,sci(SCI_GETTEXTLENGTH));npp(WM_COMMAND,action(L"base64 decode"));check(text()=="hello","real Base64 decode");
        sci(SCI_UNDO);check(text()==encoded,"real plugin undo");
    }else if(mode==L"converter"){
        set("AB");npp(WM_COMMAND,action(L"ascii -> hex"));std::string encoded=text();encoded.erase(std::remove_if(encoded.begin(),encoded.end(),[](unsigned char c){return c==' '||c=='\r'||c=='\n';}),encoded.end());
        check(encoded=="4142","real ASCII to HEX");sci(SCI_SETSEL,0,sci(SCI_GETTEXTLENGTH));npp(WM_COMMAND,action(L"hex -> ascii"));check(text()=="AB","real HEX to ASCII");
    }else if(mode==L"export"){
        destination=env(L"NOTEX_COMPAT_DEST");auto timer=SetTimer(nullptr,0,80,save_dialog);npp(WM_COMMAND,action(L"export to html"));KillTimer(nullptr,timer);check(GetFileAttributesW(destination.c_str())!=INVALID_FILE_ATTRIBUTES,"real HTML file export");
    }else if(mode==L"load-failure"){
        check(startupErrors>0,"loader reports the rejected DLL and continues");
        check(npp(NPPM_GETCURRENTBUFFERID)!=0 && text()=="seed","healthy document remains available");
    }else if(mode==L"factory-failure"){
        sci(SCI_APPENDTEXT,1,LPARAM("!"));npp(NPPM_MENUCOMMAND,0,10002);npp(NPPM_MENUCOMMAND,0,46165);
        check(text()=="seed!" && sci(SCI_GETMODIFY) && sci(SCI_CANUNDO),"failed external factory preserves draft and undo");
        check(externalEvents==0,"failed external factory has no success notification");
        check(sci(SCI_GETDOCPOINTER)==SendMessageW(host._scintillaSecondHandle,SCI_GETDOCPOINTER,0,0),"failed factory retains shared document");
        check(npp(NPPM_SETBUFFERLANGTYPE,npp(NPPM_GETCURRENTBUFFERID),L_CPP),"builtin language usable after factory failure");
    }else if(mode==L"callback-failures"){
        CommunicationInfo info{};info.internalMsg=99;info.srcModuleName=L"CompatProbe.dll";
        check(npp(NPPM_MSGTOPLUGIN,WPARAM(L"Throwing.dll"),LPARAM(&info)),"throwing recipient found");
        // Faulting plugin is loaded first and owns command 22000.
        npp(WM_COMMAND,22000);sci(SCI_APPENDTEXT,1,LPARAM("!"));check(text().back()=='!',"host survives native callbacks");
    }else check(false,"known mode");
    hex("after",text());std::fprintf(report,"PASS complete\n");std::fclose(report);ExitProcess(0);
}
static void CALLBACK ready(HWND,UINT,UINT_PTR timer,DWORD){KillTimer(nullptr,timer);run();}
extern "C" BOOL isUnicode(){return TRUE;}
extern "C" void setInfo(NppData value){host=value;if(env(L"NOTEX_COMPAT_MODE")==L"load-failure")SetTimer(nullptr,0,70,dismiss_loader_error);}
extern "C" const wchar_t* getName(){return L"Language and Plugin Compatibility Probe";}
extern "C" FuncItem* getFuncsArray(int *count){*count=1;wcscpy_s(command._itemName,L"Private compatibility probe");command._pFunc=run;return &command;}
extern "C" void beNotified(SCNotification *notice){
    if(notice->nmhdr.code==NPPN_READY)SetTimer(nullptr,0,80,ready);
    if(armed && notice->nmhdr.code==SCN_MODIFIED){
        if(notice->modificationType&SC_MOD_BEFOREINSERT)++beforeInsert;
        if((notice->modificationType&SC_MOD_INSERTTEXT)&&notice->length==4){
            ++modified;const std::string captured(notice->text,4);
            if(!nested){nested=true;sci(SCI_APPENDTEXT,1,LPARAM("z"));}
            stable &= captured==std::string("A\0BC",4) && std::string(notice->text,4)==captured;
        }
    }
    if(notice->nmhdr.code==NPPN_LANGCHANGED)++langEvents;
    if(notice->nmhdr.code==NPPN_EXTERNALLEXERBUFFER)++externalEvents;
}
extern "C" LRESULT messageProc(UINT message,WPARAM,LPARAM l){
    if(message==NPPM_MSGTOPLUGIN && l){++calls;auto &info=*reinterpret_cast<CommunicationInfo*>(l);if(info.internalMsg==7 && npp(NPPM_GETCURRENTBUFFERID)) *static_cast<int*>(info.info)=77;}
    return FALSE; // Relay success is recipient existence, not this return value.
}
