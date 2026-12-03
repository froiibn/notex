#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstring>
#include "PluginInterface.h"
#include "ILexer.h"
#include "LexerModule.h"
extern const Lexilla::LexerModule lmHTML, lmXML, lmPHPSCRIPT;
extern const Lexilla::LexerModule lmCPP, lmPython, lmCss, lmSQL, lmJSON;
static FuncItem item{};static void noop(){}
extern "C" __declspec(dllexport) Scintilla::ILexer5 *CreateReferenceLexer(const char *name){
    if(!std::strcmp(name,"hypertext"))return lmHTML.Create();
    if(!std::strcmp(name,"xml"))return lmXML.Create();
    if(!std::strcmp(name,"phpscript"))return lmPHPSCRIPT.Create();
    if(!std::strcmp(name,"cpp"))return lmCPP.Create();
    if(!std::strcmp(name,"python"))return lmPython.Create();
    if(!std::strcmp(name,"css"))return lmCss.Create();
    if(!std::strcmp(name,"sql"))return lmSQL.Create();
    if(!std::strcmp(name,"json"))return lmJSON.Create();
    return nullptr;
}
extern "C" BOOL isUnicode(){return TRUE;}
extern "C" const wchar_t *getName(){return L"Untouched HTML reference fixture";}
extern "C" void setInfo(NppData){}
extern "C" FuncItem *getFuncsArray(int *count){*count=1;wcscpy_s(item._itemName,L"Native reference fixture");item._pFunc=noop;return &item;}
extern "C" void beNotified(SCNotification*){}
extern "C" LRESULT messageProc(UINT,WPARAM,LPARAM){return TRUE;}
