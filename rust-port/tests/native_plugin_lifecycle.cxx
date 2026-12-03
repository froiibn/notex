#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <string>
#include <vector>
#include "PluginInterface.h"

static NppData host{};
static FuncItem command{};
static std::wstring directory;
static std::wstring openedPath;
static uptr_t openedId;
static std::vector<unsigned> events;
static bool testing;
static bool beforeSaveSawOldContents;
static bool beforeCloseHadBuffer;
static bool afterCloseLostBuffer;
static bool beforeOpenHadPath;
static bool beforeOpenKeptView;
static bool beforeShutdownSeen;
static unsigned closeCountAtShutdown;
static unsigned startupOpenCount;
static bool startupBuffersWereActive = true;

static LRESULT npp(UINT message, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._nppHandle, message, w, l);
}

static std::wstring bufferPath(uptr_t id) {
    const auto length = npp(NPPM_GETFULLPATHFROMBUFFERID, id);
    if (length < 0 || length > 32767)
        return {};
    std::wstring text(static_cast<size_t>(length) + 1, L'\0');
    if (npp(NPPM_GETFULLPATHFROMBUFFERID, id, reinterpret_cast<LPARAM>(text.data())) != length)
        return {};
    text.resize(static_cast<size_t>(length));
    return text;
}

static std::string bytesOnDisk(const std::wstring &path) {
    const auto file = CreateFileW(path.c_str(), GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, 0, nullptr);
    if (file == INVALID_HANDLE_VALUE)
        return {};
    char data[128]{};
    DWORD length = 0;
    ReadFile(file, data, sizeof(data), &length, nullptr);
    CloseHandle(file);
    return {data, length};
}

static void run() {
    const auto startup = directory + L"\\startup.txt";
    const bool startupOrdered = events == std::vector<unsigned>{
        NPPN_TBMODIFICATION, NPPN_FILEBEFORELOAD, NPPN_FILEBEFOREOPEN,
        NPPN_FILEOPENED, NPPN_FILEBEFORELOAD, NPPN_FILEBEFOREOPEN,
        NPPN_FILEOPENED, NPPN_READY};
    events.clear();
    testing = true;
    openedPath = directory + L"\\opened.txt";
    const auto missing = directory + L"\\missing.txt";
    const auto open = [](const std::wstring &path) {
        return npp(NPPM_DOOPEN, 0, reinterpret_cast<LPARAM>(path.c_str()));
    };
    const auto startupId = npp(NPPM_GETCURRENTBUFFERID);
    const bool launched = bufferPath(startupId) == startup && !open(missing) && open(openedPath);
    const auto savedId = npp(NPPM_GETCURRENTBUFFERID);
    // Append to the real editor. The before-save callback appends again.
    SendMessageA(host._scintillaMainHandle, SCI_APPENDTEXT, 1, reinterpret_cast<LPARAM>("a"));
    const bool saved = npp(NPPM_SAVECURRENTFILE) && bytesOnDisk(openedPath) == "oldab";

    constexpr unsigned CloneToOtherView = 407;
    npp(WM_COMMAND, CloneToOtherView);
    npp(NPPM_MENUCOMMAND, 0, 41003); // IDM_FILE_CLOSE
    const bool cloneStillOpen = bufferPath(savedId) == openedPath;
    npp(NPPM_MENUCOMMAND, 0, 41003);
    const bool operationsOrdered = events == std::vector<unsigned>{
        NPPN_FILEBEFORELOAD, NPPN_FILELOADFAILED, NPPN_FILEBEFORELOAD, NPPN_FILEBEFOREOPEN,
        NPPN_FILEOPENED, NPPN_FILEBEFORESAVE, NPPN_FILESAVED, NPPN_FILEBEFORECLOSE,
        NPPN_FILEBEFORECLOSE, NPPN_FILECLOSED};
    const bool success = startupOrdered && startupOpenCount == 2 && startupBuffersWereActive
        && launched && openedId == static_cast<uptr_t>(savedId)
        && saved && cloneStillOpen && operationsOrdered && beforeOpenHadPath && beforeOpenKeptView
        && beforeSaveSawOldContents && beforeCloseHadBuffer && afterCloseLostBuffer;
    const auto report = directory + L"\\lifecycle.txt";
    if (FILE *file = _wfopen(report.c_str(), L"wb")) {
        std::fprintf(file, "%s startup=%d startup-active=%d/%u open=%d saved=%d clone=%d order=%d path=%d view=%d disk=%d preclose=%d postclose=%d\n",
            success ? "PASS" : "FAIL", startupOrdered, startupBuffersWereActive, startupOpenCount, launched, saved, cloneStillOpen,
            operationsOrdered, beforeOpenHadPath, beforeOpenKeptView, beforeSaveSawOldContents,
            beforeCloseHadBuffer, afterCloseLostBuffer);
        for (const auto code : events)
            std::fprintf(file, "%u ", code);
        std::fclose(file);
    }
    testing = false;
}

extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) const wchar_t *getName() { return L"Native plugin lifecycle"; }
extern "C" __declspec(dllexport) void setInfo(NppData data) {
    host = data;
    wchar_t path[32768]{};
    const auto length = GetEnvironmentVariableW(L"NOTEX_TEST_LIFECYCLE", path, 32768);
    if (length < 32768)
        directory.assign(path, length);
}
extern "C" __declspec(dllexport) FuncItem *getFuncsArray(int *count) {
    *count = 1;
    wcscpy_s(command._itemName, L"Run lifecycle test");
    command._pFunc = run;
    return &command;
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }
extern "C" __declspec(dllexport) void beNotified(SCNotification *event) {
    const auto code = event->nmhdr.code;
    const auto id = event->nmhdr.idFrom;
    switch (code) {
    case NPPN_TBMODIFICATION:
    case NPPN_FILEBEFORELOAD:
    case NPPN_FILELOADFAILED:
    case NPPN_FILESAVED:
        events.push_back(code);
        break;
    case NPPN_FILEOPENED:
        events.push_back(code);
        if (!testing) {
            ++startupOpenCount;
            startupBuffersWereActive &= id == static_cast<uptr_t>(npp(NPPM_GETCURRENTBUFFERID));
        }
        break;
    case NPPN_READY:
        events.push_back(code);
        PostMessageW(host._nppHandle, WM_COMMAND, command._cmdID, 0);
        break;
    case NPPN_BEFORESHUTDOWN:
        beforeShutdownSeen = !bufferPath(npp(NPPM_GETCURRENTBUFFERID)).empty();
        break;
    case NPPN_FILEBEFOREOPEN:
        events.push_back(code);
        if (testing) {
            openedId = id;
            beforeOpenHadPath = bufferPath(id) == openedPath;
            beforeOpenKeptView = static_cast<uptr_t>(npp(NPPM_GETCURRENTBUFFERID)) != id;
        }
        break;
    case NPPN_FILEBEFORESAVE:
        events.push_back(code);
        beforeSaveSawOldContents = id == openedId && bufferPath(id) == openedPath
            && bytesOnDisk(openedPath) == "old";
        SendMessageA(host._scintillaMainHandle, SCI_APPENDTEXT, 1, reinterpret_cast<LPARAM>("b"));
        break;
    case NPPN_FILEBEFORECLOSE:
        events.push_back(code);
        beforeCloseHadBuffer = id == openedId && bufferPath(id) == openedPath;
        break;
    case NPPN_FILECLOSED:
        events.push_back(code);
        afterCloseLostBuffer = id == openedId && bufferPath(id).empty();
        if (beforeShutdownSeen && bufferPath(id).empty())
            ++closeCountAtShutdown;
        break;
    case NPPN_SHUTDOWN:
        if (FILE *file = _wfopen((directory + L"\\shutdown.txt").c_str(), L"wb")) {
            std::fputs(beforeShutdownSeen && closeCountAtShutdown == 2 ? "shutdown" : "FAIL", file);
            std::fclose(file);
        }
        break;
    }
}
