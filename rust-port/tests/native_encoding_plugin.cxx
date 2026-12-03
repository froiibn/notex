#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <cwchar>
#include <string>
#include <string_view>
#include "PluginInterface.h"

static NppData host{};
static FuncItem command{};
static std::string failures;

static LRESULT npp(UINT msg, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._nppHandle, msg, w, l);
}
static LRESULT edit(HWND editor, UINT msg, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(editor, msg, w, l);
}
static std::string bytes(HWND editor) {
    const auto length = static_cast<size_t>(edit(editor, SCI_GETTEXTLENGTH));
    std::string data(length + 1, '\0');
    edit(editor, SCI_GETTEXT, data.size(), reinterpret_cast<LPARAM>(data.data()));
    data.resize(length);
    return data;
}
static void check(bool value, int line) {
    if (!value)
        failures += " " + std::to_string(line);
}
#define expect(value) check((value), __LINE__)
static void run() {
    wchar_t mode[40]{};
    GetEnvironmentVariableW(L"NOTEX_ENCODING_MODE", mode, 40);
    const std::wstring_view action(mode);
    const HWND main = host._scintillaMainHandle;
    const HWND sub = host._scintillaSecondHandle;
    constexpr char utf8Data[] = "A\0\xea\xb0\x80\xf0\x9f\x99\x82\r\nZ";
    constexpr char rawData[] = "\xff\xfe" "A\0\0\0\x00\xac\x3d\xd8\x42\xde\r\0\n\0Z\0";
    std::string utf8(utf8Data, sizeof(utf8Data) - 1);
    std::string raw(rawData, sizeof(rawData) - 1);

    if (action == L"setascii") {
        const auto id = npp(NPPM_GETCURRENTBUFFERID);
        expect(id != 0 && bytes(main).empty());
        expect(npp(NPPM_SETBUFFERENCODING, id, 5) != 0);
        expect(npp(NPPM_GETBUFFERENCODING, id) == 5);
        expect(npp(NPPM_SETBUFFERENCODING, id, 8) == 0);
        expect(npp(NPPM_DECODESCI, 0) == 5);
        expect(bytes(main).empty());
    } else if (action == L"legacy") {
        const std::string text = "<?xml version=\"1.0\" encoding=\"windows-1251\"?>\n"
            "<a>\xd0\x9f\xd1\x80\xd0\xb8\xd0\xb2\xd0\xb5\xd1\x82</a>\n";
        expect(bytes(main) == text && edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8);
        expect(npp(NPPM_DECODESCI, 0) == 4);
        expect(bytes(main) == text && edit(main, SCI_GETCODEPAGE) == 0);
        expect(npp(NPPM_SAVECURRENTFILE) != 0);
        expect(npp(NPPM_GETBUFFERENCODING, npp(NPPM_GETCURRENTBUFFERID)) == 4);
        expect(npp(NPPM_ENCODESCI, 0) == 4);
        expect(npp(NPPM_GETBUFFERENCODING, npp(NPPM_GETCURRENTBUFFERID)) == 4);
        expect(bytes(main) == text && edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8);
        expect(npp(NPPM_SAVECURRENTFILE) != 0);
    } else if (action == L"ascii") {
        const std::string text = "plain ASCII\r\n";
        expect(bytes(main) == text);
        expect(npp(NPPM_ENCODESCI, 0) == 5);
        expect(npp(NPPM_GETBUFFERENCODING, npp(NPPM_GETCURRENTBUFFERID)) == 5);
        expect(npp(NPPM_DECODESCI, 0) == 5 && edit(main, SCI_GETCODEPAGE) == 0);
        expect(bytes(main) == text && npp(NPPM_SAVECURRENTFILE) != 0);
    } else if (action == L"restore") {
        raw[2] = 'B';
        utf8[0] = 'B';
        expect(edit(main, SCI_GETCODEPAGE) == 0 && bytes(main) == raw && bytes(sub) == raw);
        expect(npp(NPPM_ENCODESCI, 1) == 3);
        expect(edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8 && bytes(main) == utf8 && bytes(sub) == utf8);
        expect(npp(NPPM_SAVECURRENTFILE) != 0);
    } else if (action == L"readonly") {
        expect(edit(main, SCI_GETREADONLY) && bytes(main) == utf8);
        expect(npp(NPPM_DECODESCI, 0) == -1 && npp(NPPM_ENCODESCI, 0) == -1);
        expect(bytes(main) == utf8 && edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8);
    } else {
        expect(bytes(main) == utf8 && edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8);
        expect(npp(NPPM_ENCODESCI, 9) == -1 && npp(NPPM_DECODESCI, 9) == -1);
        npp(WM_COMMAND, 407);
        expect(edit(main, SCI_GETDOCPOINTER) == edit(sub, SCI_GETDOCPOINTER));
        edit(main, SCI_GOTOPOS, 5);
        expect(npp(NPPM_DECODESCI, 0) == 3);
        expect(edit(main, SCI_GETCODEPAGE) == 0 && edit(sub, SCI_GETCODEPAGE) == 0);
        expect(bytes(main) == raw && bytes(sub) == raw && !edit(main, SCI_CANUNDO));
        expect(edit(main, SCI_GETCURRENTPOS) == 0);
        const auto id = npp(NPPM_GETCURRENTBUFFERID);
        expect(id && npp(NPPM_GETBUFFERENCODING, id) == 3);
        if (action == L"roundtrip") {
            expect(npp(NPPM_ENCODESCI, 1) == 3);
            expect(edit(main, SCI_GETCODEPAGE) == SC_CP_UTF8 && bytes(main) == utf8 && bytes(sub) == utf8);
            expect(!edit(main, SCI_CANUNDO));
            expect(npp(NPPM_SAVECURRENTFILE) != 0);
        } else {
            const char value = 'B';
            edit(main, SCI_SETTARGETRANGE, 2, 3);
            edit(main, SCI_REPLACETARGET, 1, reinterpret_cast<LPARAM>(&value));
            raw[2] = value;
            expect(bytes(main) == raw && bytes(sub) == raw);
            if (action == L"rawsave") {
                expect(npp(NPPM_SAVECURRENTFILE) != 0);
                expect(bytes(main) == raw && edit(main, SCI_GETCODEPAGE) == 0);
            } else if (action == L"xmlexport") {
                wchar_t path[MAX_PATH]{};
                expect(GetEnvironmentVariableW(L"NOTEX_ENCODING_XML", path, MAX_PATH) > 0);
                expect(npp(NPPM_SAVECURRENTSESSION, 0, reinterpret_cast<LPARAM>(path)) != 0);
            }
        }
    }
    wchar_t path[MAX_PATH]{};
    if (GetEnvironmentVariableW(L"NOTEX_ENCODING_RESULT", path, MAX_PATH)) {
        if (FILE* file = _wfopen(path, L"wb")) {
            std::fprintf(file, "%s%s\n", failures.empty() ? "PASS" : "FAIL", failures.c_str());
            std::fclose(file);
        }
    }
    PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
}
static void CALLBACK tick(HWND, UINT, UINT_PTR timer, DWORD) {
    KillTimer(nullptr, timer);
    run();
}
extern "C" BOOL isUnicode() { return TRUE; }
extern "C" void setInfo(NppData value) { host = value; }
extern "C" const wchar_t* getName() { return L"Native Encoding Fixture"; }
extern "C" FuncItem* getFuncsArray(int* count) {
    *count = 1;
    const wchar_t name[] = L"Verify Plugin Encoding";
    std::wmemcpy(command._itemName, name, sizeof(name) / sizeof(wchar_t));
    command._pFunc = run;
    return &command;
}
extern "C" void beNotified(SCNotification* note) {
    if (note->nmhdr.code == NPPN_READY)
        SetTimer(nullptr, 0, 30, tick);
}
extern "C" LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }



