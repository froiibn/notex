#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdexcept>
#include <cstdlib>
#include <cstring>
#include "PluginInterface.h"
static FuncItem item{};
static void fail(){throw std::runtime_error("intentional private callback fixture");}
static bool stage(const char *name){auto value=std::getenv("NOTEX_CALLBACK_STAGE");return value && !std::strcmp(value,name);}
extern "C" BOOL isUnicode(){if(stage("unicode"))fail();return !stage("ansi");}
extern "C" const wchar_t *getName(){if(stage("name"))fail();return stage("name-null")?nullptr:L"Private throwing callback fixture";}
extern "C" void setInfo(NppData){if(stage("info"))fail();}
extern "C" FuncItem *getFuncsArray(int *count){if(stage("functions"))fail();*count=stage("functions-negative")?-1:1;wcscpy_s(item._itemName,L"Throw private exception");item._pFunc=fail;return stage("functions-null")?nullptr:&item;}
extern "C" void beNotified(SCNotification *n){if(n->nmhdr.code==NPPN_BUFFERACTIVATED || n->nmhdr.code==SCN_MODIFIED)fail();}
extern "C" LRESULT messageProc(UINT,WPARAM,LPARAM){fail();return FALSE;}
