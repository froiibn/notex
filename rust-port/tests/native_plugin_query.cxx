#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shlwapi.h>
#include <array>
#include <cstdio>
#include <cwchar>
#include <string>
#include <string_view>
#include "PluginInterface.h"

static NppData host{};
static FuncItem command{};
static FILE* result;
static int failures;
static bool upstream;
static LRESULT npp(UINT msg, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._nppHandle, msg, w, l);
}
static LRESULT edit(UINT msg, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._scintillaMainHandle, msg, w, l);
}
template <typename T> static LPARAM ptr(T* value) {
    return reinterpret_cast<LPARAM>(value);
}
static void check(bool passed, const char* name) {
    std::fprintf(result, "%s %s\n", passed ? "PASS" : "FAIL", name);
    std::fflush(result);
    failures += !passed;
}
static void check_string(UINT message, std::wstring_view expected, const char* name, WPARAM capacity = 2048) {
    std::array<wchar_t, 2048> value{};
    value.fill(L'!');
    check(npp(message, capacity, ptr(value.data())) == 1 &&
          value[expected.size()] == 0 && value[expected.size() + 1] == L'!' &&
          std::wstring_view(value.data(), expected.size()) == expected, name);
}
static void check_two_call(UINT message, const std::wstring& expected, bool bool_copy, const char* name) {
    const auto length = npp(message);
    std::array<wchar_t, 2048> value{};
    value.fill(L'!');
    const auto too_small = npp(message, expected.size(), ptr(value.data()));
    const bool untouched = value[0] == L'!';
    const auto copied = npp(message, expected.size() + 1, ptr(value.data()));
    check(length == static_cast<LRESULT>(expected.size()) && !too_small && untouched &&
          copied == (bool_copy ? 1 : length) &&
          expected == value.data() && value[expected.size() + 1] == L'!', name);
}
static void allocator() {
    int first = 777, remainder = 777, exhausted = 777;
    check(npp(NPPM_ALLOCATEINDICATOR, 1, ptr(&first)) == TRUE && first == 9 &&
          npp(NPPM_ALLOCATEINDICATOR, 11, ptr(&remainder)) == TRUE && remainder == 10 &&
          npp(NPPM_ALLOCATEINDICATOR, 1, ptr(&exhausted)) == FALSE && exhausted == 777,
          "indicator IDs use 9..20 and exhausted output is unchanged");
    int cmd = 777, marker = 777;
    check(!npp(NPPM_ALLOCATECMDID, 0, ptr(&cmd)) && cmd == 0 &&
          !npp(NPPM_ALLOCATEMARKER, 0, ptr(&marker)) && marker == 0,
          "invalid command and marker allocations zero output");
}
static void working_file() {
    wchar_t path[2048]{};
    GetEnvironmentVariableW(L"NOTEX_ABI_DOTFILE", path, 2048);
    std::wstring directory(path);
    directory.resize(directory.rfind(L'\\'));
    check_string(NPPM_GETFULLCURRENTPATH, path, "full current path, Unicode", 0);
    check_string(NPPM_GETCURRENTDIRECTORY, directory, "current directory, Unicode");
    check_string(NPPM_GETFILENAME, L".settings", "dotfile name");
    check_string(NPPM_GETNAMEPART, L"", "dotfile stem");
    check_string(NPPM_GETEXTPART, L".settings", "dotfile suffix");
    std::array<wchar_t, 16> value{};
    value.fill(L'!');
    check(!npp(NPPM_GETFILENAME, 9, ptr(value.data())) && value[0] == L'!' &&
          npp(NPPM_GETFILENAME, 10, ptr(value.data())) && value[9] == 0 && value[10] == L'!',
          "current path exact-size and small buffer conventions");
    alignas(wchar_t) std::array<unsigned char, 16> unaligned{};
    unaligned.fill(0xa5);
    if (!upstream) check(!npp(NPPM_GETFILENAME, 10, ptr(unaligned.data() + 1)) &&
             unaligned[1] == 0xa5 && !npp(NPPM_GETFILENAME, 10),
          "null and unaligned current path pointers rejected");
}
static void editor_text() {
    edit(SCI_SETTEXT, 0, ptr("alpha beta\r\nline\r\n"));
    edit(SCI_SETSEL, 2, 2);
    check_string(NPPM_GETCURRENTWORD, L"alpha", "word expansion return", 0);
    check(edit(SCI_GETSELECTIONSTART) == 0 && edit(SCI_GETSELECTIONEND) == 5,
          "word expansion updates system selection");
    edit(SCI_SETMULTIPLESELECTION, 1);
    edit(SCI_SETEOLMODE, SC_EOL_CRLF);
    edit(SCI_SETSEL, 0, 5);
    edit(SCI_ADDSELECTION, 10, 6);
    if (!upstream) check_string(NPPM_GETCURRENTWORD, L"alpha\r\nbeta\r\n", "multi-selection text and EOLs");
    check_string(NPPM_GETCURRENTLINESTR, L"alpha beta\r\n", "current line includes CRLF", 0);
    auto text = std::string(2046, 'x') + "\r\n";
    edit(SCI_SETTEXT, 0, ptr(text.c_str()));
    edit(SCI_SETSEL, 0, 0);
    check_string(NPPM_GETCURRENTLINESTR, L"", "2048 byte current line returns empty", 1);
    text = std::string(2045, 'x') + "\r\n";
    edit(SCI_SETTEXT, 0, ptr(text.c_str()));
    std::array<wchar_t, 2049> value{};
    value.fill(L'!');
    check(npp(NPPM_GETCURRENTLINESTR, 2048, ptr(value.data())) == 1 &&
          value[2045] == L'\r' && value[2046] == L'\n' && value[2047] == 0 &&
          value[2048] == L'!', "2047 byte current line fits");
    edit(SCI_SETTEXT, 0, ptr("alpha \xed\x95\x9c\xea\xb8\x80\r\n"));
    edit(SCI_SETSEL, 6, 9);
    check_string(NPPM_GETCURRENTWORD, L"\xd55c", "UTF-8 selected word conversion");
    edit(SCI_SETTEXT, 0, ptr("\xea\xb0\x80\xea\xb0\x81 (dir/file.txt)\r\n"));
    edit(SCI_SETSEL, 16, 16);
    check_string(NPPM_GETFILENAMEATCURSOR, L"dir/file.txt", "UTF-8 caret maps to pathname");
    edit(SCI_SETSEL, 8, 20);
    check_string(NPPM_GETFILENAMEATCURSOR, L"dir/file.txt", "file at cursor prioritizes selected slash");
    edit(SCI_SETTEXT, 0, ptr("abc"));
    edit(SCI_SETSEL, 0, 0);
    value.fill(L'!');
    check(!npp(NPPM_GETCURRENTWORD, 3, ptr(value.data())) && value[0] == L'!',
          "too-small word buffer stays untouched");
    for (int i = 0; !upstream && i < 2; ++i) {
        edit(SCI_SETEOLMODE, i ? SC_EOL_LF : SC_EOL_CR);
        edit(SCI_SETSEL, 0, 1);
        edit(SCI_ADDSELECTION, 3, 2);
        check_string(NPPM_GETCURRENTWORD, i ? L"a\nc\n" : L"a\rc\r",
                     i ? "LF multi-selection" : "CR multi-selection");
    }
    edit(SCI_SETSAVEPOINT);
}
static void languages() {
    struct Case { UINT message; WPARAM id; std::wstring_view expected; };
    const Case cases[] {
        {NPPM_GETLANGUAGENAME, L_TEXT, L"Normal text"},
        {NPPM_GETLANGUAGEDESC, L_TEXT, L"Normal text file"},
        {NPPM_GETLANGUAGENAME, L_CPP, L"C++"},
        {NPPM_GETLANGUAGEDESC, L_CPP, L"C++ source file"},
        {NPPM_GETLANGUAGENAME, L_PYTHON, L"Python"},
        {NPPM_GETLANGUAGEDESC, L_PYTHON, L"Python file"},
        {NPPM_GETLANGUAGENAME, L_USER, L"udf"},
        {NPPM_GETLANGUAGEDESC, L_USER, L"User Defined language file"},
        {NPPM_GETLANGUAGENAME, static_cast<WPARAM>(-1), L"Normal text"},
        {NPPM_GETLANGUAGEDESC, static_cast<WPARAM>(-1), L"Normal text file"},
    };
    bool passed = true;
    for (const auto& item : cases) {
        std::array<wchar_t, 128> value{};
        value.fill(L'!');
        const auto units = static_cast<LRESULT>(item.expected.size());
        if (npp(item.message, item.id) != units ||
            npp(item.message, item.id, ptr(value.data())) != units ||
            item.expected != std::wstring_view(value.data(), item.expected.size()) ||
            value[item.expected.size()] != 0 || value[item.expected.size() + 1] != L'!')
            passed = false;
    }
    check(passed, "original language display names, descriptions and fallback IDs");
}
static void paths() {
    wchar_t buffer[2048]{};
    GetModuleFileNameW(nullptr, buffer, 2048);
    std::wstring executable(buffer);
    std::wstring install = executable.substr(0, executable.rfind(L'\\'));
    GetEnvironmentVariableW(L"NOTEX_ABI_PROFILE", buffer, 2048);
    std::wstring profile(buffer);
    check_string(NPPM_GETNPPFULLFILEPATH, executable, "executable path as legacy BOOL", 0);
    check_string(NPPM_GETNPPDIRECTORY, install, "executable directory as legacy BOOL");
    check_two_call(NPPM_GETPLUGINHOMEPATH, install + L"\\plugins", false, "plugin root matches installation");
    if (!GetEnvironmentVariableW(L"NOTEX_ABI_UPSTREAM", buffer, 2048)) {
        check_two_call(NPPM_GETNPPSETTINGSDIRPATH, profile, false, "settings directory two-call length");
        check_two_call(NPPM_GETPLUGINSCONFIGDIR, profile + L"\\plugins\\Config", true,
                       "plugin settings two-call query, legacy BOOL write");
        const auto attributes = GetFileAttributesW((profile + L"\\plugins\\Config").c_str());
        check(attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY),
              "plugin config is usable");
    }
    std::array<wchar_t, 3> cloud{L'?', L'?', L'?'};
    check(!npp(NPPM_GETSETTINGSONCLOUDPATH) &&
          !npp(NPPM_GETSETTINGSONCLOUDPATH, 1, ptr(cloud.data())) &&
          cloud[0] == 0 && cloud[1] == L'?', "unset cloud path successful empty output");
    if (!upstream) check(npp(NPPM_GETCURRENTNATIVELANGENCODING) == CP_UTF8, "native localization code page");
}
static DWORD WINAPI foreign_thread(void*) {
    std::array<wchar_t, 16> text{};
    text.fill(L'!');
    check(!npp(NPPM_GETFILENAME, text.size(), ptr(text.data())) && text[0] == L'!',
          "cross-thread pointer is rejected");
    std::fprintf(result, "TOTAL %d\n", failures);
    std::fclose(result);
    PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
    return 0;
}
static void run() {
    wchar_t destination[2048]{};
    GetEnvironmentVariableW(L"NOTEX_ABI_RESULT", destination, 2048);
    result = _wfopen(destination, L"wb");
    if (!result) return;
    upstream = GetEnvironmentVariableW(L"NOTEX_ABI_UPSTREAM", destination, 2048) != 0;
    working_file();
    editor_text();
    paths();
    languages();
    if (!upstream) allocator();
    if (!GetEnvironmentVariableW(L"NOTEX_ABI_UPSTREAM", destination, 2048)) {
        if (auto thread = CreateThread(nullptr, 0, foreign_thread, nullptr, 0, nullptr)) {
            CloseHandle(thread);
            return;
        }
        check(false, "cross-thread fixture starts");
    }
    std::fprintf(result, "TOTAL %d\n", failures);
    std::fclose(result);
    PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
}
static void CALLBACK tick(HWND, UINT, UINT_PTR timer, DWORD) {
    KillTimer(nullptr, timer);
    run();
}
extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) void setInfo(NppData value) { host = value; }
extern "C" __declspec(dllexport) const wchar_t* getName() { return L"Query ABI fixture"; }
extern "C" __declspec(dllexport) FuncItem* getFuncsArray(int* count) {
    *count = 1;
    const wchar_t name[] = L"Verify queries";
    std::wmemcpy(command._itemName, name, sizeof(name) / sizeof(wchar_t));
    command._pFunc = run;
    return &command;
}
extern "C" __declspec(dllexport) void beNotified(SCNotification* note) {
    if (note->nmhdr.code == NPPN_READY)
        SetTimer(nullptr, 0, 80, tick);
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }



