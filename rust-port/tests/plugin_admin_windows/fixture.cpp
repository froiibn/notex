#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <string>
#include "PluginInterface.h"

#ifndef TEST_GENERATION
#define TEST_GENERATION 0
#endif

static NppData host;
static FuncItem item;
static std::wstring root, phase;
static UINT_PTR timer;
static unsigned step, ticks;

static std::wstring env(const wchar_t *name) {
    wchar_t text[32768]{};
    GetEnvironmentVariableW(name, text, 32768);
    return text;
}

static void report(const wchar_t *file, unsigned value) {
    if (auto output = _wfopen((root + L"\\" + file).c_str(), L"wb")) {
        std::fprintf(output, "%u\n", value);
        std::fclose(output);
    }
}

static HWND error_dialog() {
    HWND result = nullptr;
    EnumThreadWindows(GetCurrentThreadId(), [](HWND window, LPARAM data) -> BOOL {
        wchar_t name[400]{};
        GetWindowTextW(window, name, 400);
        if (!IsWindowVisible(window) || std::wcscmp(name, L"Plugin Catalog") != 0
            || GetDlgItem(window, 1104)) return TRUE;
        *reinterpret_cast<HWND *>(data) = window;
        return FALSE;
    }, reinterpret_cast<LPARAM>(&result));
    return result;
}

static void record_dialogs() {
    auto output = _wfopen((root + L"\\dialogs.txt").c_str(), L"wb");
    if (!output) return;
    EnumThreadWindows(GetCurrentThreadId(), [](HWND window, LPARAM state) -> BOOL {
        if (IsWindowVisible(window)) {
            wchar_t name[300]{}, type[80]{};
            GetWindowTextW(window, name, 300);
            GetClassNameW(window, type, 80);
            std::fwprintf(reinterpret_cast<FILE *>(state), L"%ls | %ls\n", type, name);
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(output));
    std::fclose(output);
}

static HWND modal(const wchar_t *title, int control=0) {
    struct Request { const wchar_t *title; int control; HWND result; } request{title, control, nullptr};
    EnumThreadWindows(GetCurrentThreadId(), [](HWND window, LPARAM data) -> BOOL {
        auto &request = *reinterpret_cast<Request *>(data);
        wchar_t text[300]{};
        GetWindowTextW(window, text, 300);
        if (IsWindowVisible(window) && std::wcscmp(text, request.title) == 0
            && (!request.control || GetDlgItem(window, request.control))) {
            request.result = window;
            return FALSE;
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&request));
    return request.result;
}

static bool picker(const wchar_t *title, const wchar_t *file) {
    const auto dialog = modal(title);
    if (!dialog) return false;
    HWND edit = nullptr;
    EnumChildWindows(dialog, [](HWND window, LPARAM output) -> BOOL {
        wchar_t name[28]{};
        GetClassNameW(window, name, 28);
        if (IsWindowVisible(window) && std::wcscmp(name, L"Edit") == 0) {
            *reinterpret_cast<HWND *>(output) = window;
            return FALSE;
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&edit));
    if (!edit) return false;
    SendMessageW(dialog, WM_NEXTDLGCTL, reinterpret_cast<WPARAM>(edit), TRUE);
    SetWindowTextW(edit, (root + L"\\" + file).c_str());
    PostMessageW(edit, WM_KEYDOWN, VK_RETURN, 0);
    PostMessageW(edit, WM_KEYUP, VK_RETURN, 0);
    return true;
}

static void command(HWND window, WPARAM id) {
    PostMessageW(window, WM_COMMAND, id, 0);
}

static void CALLBACK poll(HWND, UINT, UINT_PTR, DWORD) {
    if (++ticks > 350) {
        KillTimer(nullptr, timer);
        report(L"failed.txt", step);
        record_dialogs();
        PostQuitMessage(2);
        return;
    }
    const auto admin = modal(L"Plugins Admin", 1005);
    const auto confirmation = modal(L"Plugins Admin", IDYES);
    const auto catalog = modal(L"Plugin Catalog", 1104);
    const auto error = error_dialog();
    report(L"stage.txt", step);
    switch (step) {
        case 0:
            if (admin) { command(admin, 1005); ++step; }
            break;
        case 1:
            if (catalog) {
                if (phase == L"official" || phase == L"remote") command(catalog, 1107);
                else command(catalog, 1100);
                ++step;
            }
            break;
        case 2:
            if (phase == L"official" || phase == L"remote") {
                if (SendDlgItemMessageW(catalog, 1104, LB_GETCOUNT, 0, 0) > 15) {
                    if (phase == L"official") {
                        report(L"official.txt", 1);
                        step = 8;
                    } else {
                        SetDlgItemTextW(catalog, 1101, L"NppExport");
                        step = 11;
                    }
                }
            } else if (picker(L"Open local plugin catalog", L"catalog.json")) ++step;
            break;
        case 3:
            if (catalog && IsWindowEnabled(GetDlgItem(catalog, 1109))) {
                command(catalog, 1109);
                ++step;
            }
            break;
        case 4:
            if (picker(L"Choose the catalog plugin package", L"plugin.zip")) ++step;
            break;
        case 5:
            if (confirmation) { command(confirmation, IDYES); ++step; }
            break;
        case 6:
            if (phase == L"corrupt" || phase == L"traversal" || phase == L"sidecar") {
                if (error) {
                    report(L"refused.txt", 1);
                    command(error, IDOK);
                    step = 8;
                }
            } else if (catalog && IsWindowEnabled(GetDlgItem(catalog, 1110))) {
                report(L"queued.txt", 1);
                command(catalog, 1110);
                ++step;
            }
            break;
        case 7:
            if (confirmation) {
                report(L"restarting.txt", 1);
                command(confirmation, IDYES);
                ++step;
            }
            break;
        case 8:
            if (catalog) { command(catalog, IDCANCEL); ++step; }
            break;
        case 9:
            if (admin) { command(admin, IDCANCEL); ++step; }
            break;
        case 10:
            if (catalog) {
                command(catalog, IDCANCEL);
            } else if (admin) {
                command(admin, IDCANCEL);
            } else {
                KillTimer(nullptr, timer);
                PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
                ++step;
            }
            break;
        case 11:
            if (catalog && SendDlgItemMessageW(catalog, 1104, LB_GETCOUNT, 0, 0) == 1
                && IsWindowEnabled(GetDlgItem(catalog, 1108))) {
                command(catalog, 1108);
                step = 5;
            }
            break;
    }
}

static void CALLBACK start(HWND, UINT, UINT_PTR start_timer, DWORD) {
    KillTimer(nullptr, start_timer);
    root = env(L"NOTEX_PACKAGE_FIXTURE");
    phase = env(L"NOTEX_PACKAGE_PHASE");
    if (TEST_GENERATION != 0) {
        report(L"loaded.txt", TEST_GENERATION);
        return;
    }
    if (phase == L"verify" || GetFileAttributesW((root + L"\\restarting.txt").c_str()) != INVALID_FILE_ATTRIBUTES) {
        SetTimer(nullptr, 0, 150, [](HWND, UINT, UINT_PTR id, DWORD) {
            KillTimer(nullptr, id);
            report(L"restarted.txt", 1);
            PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
        });
        return;
    }
    timer = SetTimer(nullptr, 0, 80, poll);
    command(host._nppHandle, 48015);
}

extern "C" BOOL isUnicode() { return TRUE; }
extern "C" void setInfo(NppData data) { host = data; }
extern "C" const wchar_t *getName() {
    return TEST_GENERATION ? L"Package DLL Fixture" : L"Package Test Harness";
}
static void noop() {}
extern "C" FuncItem *getFuncsArray(int *count) {
    *count = 1;
    std::wcscpy(item._itemName, L"Package validation");
    item._pFunc = noop;
    return &item;
}
extern "C" void beNotified(SCNotification *event) {
    if (event->nmhdr.code == NPPN_READY) SetTimer(nullptr, 0, 90, start);
}
extern "C" LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }
