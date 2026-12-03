// Native exceptions must end on the native side of the Rust FFI boundary.
// This is an ABI adapter, not a sandbox for arbitrary native memory faults.
#include <windows.h>
#include "../../PowerEditor/src/MISC/PluginsManager/PluginInterface.h"
static_assert(sizeof(void*)==8, "notex supports 64-bit Windows only");
static_assert(sizeof(NppData)==24 && sizeof(FuncItem)==152 && sizeof(ShortcutKey)==4,
    "PluginInterface.h must retain the Win64 plugin ABI");

template<class Callback> static int guarded(const char *context, Callback call) noexcept {
    try { call(); return 1; }
    catch (...) {
        OutputDebugStringA("notex: native plugin exception in ");
        OutputDebugStringA(context);OutputDebugStringA("\n");
        SetLastError(ERROR_UNHANDLED_EXCEPTION);return 0;
    }
}
extern "C" {
int notex_plugin_unicode(void *fn, int *value) noexcept {
    return guarded("isUnicode",[&]{*value=reinterpret_cast<BOOL(__cdecl*)()>(fn)();});
}
int notex_plugin_name(void *fn, const wchar_t **value) noexcept {
    return guarded("getName",[&]{*value=reinterpret_cast<const wchar_t*(__cdecl*)()>(fn)();});
}
int notex_plugin_info(void *fn, NppData data) noexcept {
    return guarded("setInfo",[&]{reinterpret_cast<void(__cdecl*)(NppData)>(fn)(data);});
}
int notex_plugin_functions(void *fn, int *count, void **value) noexcept {
    return guarded("getFuncsArray",[&]{*value=reinterpret_cast<FuncItem*(__cdecl*)(int*)>(fn)(count);});
}
int notex_plugin_command(void *fn) noexcept {
    return guarded("command",[&]{reinterpret_cast<void(__cdecl*)()>(fn)();});
}
int notex_plugin_notify(void *fn, void *event) noexcept {
    return guarded("beNotified",[&]{reinterpret_cast<void(__cdecl*)(SCNotification*)>(fn)(static_cast<SCNotification*>(event));});
}
int notex_plugin_message(void *fn, UINT message, WPARAM w, LPARAM l) noexcept {
    return guarded("messageProc",[&]{reinterpret_cast<LRESULT(__cdecl*)(UINT,WPARAM,LPARAM)>(fn)(message,w,l);});
}
int notex_external_count(void *fn, int *count) noexcept {
    return guarded("GetLexerCount",[&]{*count=reinterpret_cast<int(WINAPI*)()>(fn)();});
}
int notex_external_name(void *fn, unsigned index, char *name, int capacity) noexcept {
    return guarded("GetLexerName",[&]{reinterpret_cast<void(WINAPI*)(unsigned,char*,int)>(fn)(index,name,capacity);});
}
int notex_external_create(void *fn, const char *name, void **lexer) noexcept {
    return guarded("CreateLexer",[&]{*lexer=reinterpret_cast<void*(WINAPI*)(const char*)>(fn)(name);});
}
}
