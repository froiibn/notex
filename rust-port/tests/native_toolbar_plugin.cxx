
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <cstdio>
#include <cwchar>
#include <initializer_list>
#include "PluginInterface.h"

static NppData host{};
static FuncItem actions[2]{};
static HWND toolbar{};
static HWND rebar{};
static bool popupSeen = false;
static FILE* result{};
static bool good = true;
static int iconSetNotices = 0;
static UINT_PTR notifiedIconSet{};
static bool validIconSetNotice = true;

static LRESULT npp(UINT message, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._nppHandle, message, w, l);
}
static LRESULT tb(UINT message, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(toolbar, message, w, l);
}
static void check(bool value, int line) {
    if (!value) {
        std::fprintf(result, "FAIL %d\n", line);
        good = false;
    }
}
#define expect(value) check((value), __LINE__)
static void choose_icon_set(UINT command, int choice) {
    const int previous = static_cast<int>(npp(NPPM_GETTOOLBARICONSETCHOICE));
    const int notices = iconSetNotices;
    npp(WM_COMMAND, command);
    expect(npp(NPPM_GETTOOLBARICONSETCHOICE) == choice);
    expect(iconSetNotices == notices + (previous != choice));
    if (previous != choice) {
        expect(validIconSetNotice && notifiedIconSet == static_cast<UINT_PTR>(choice));
    }
}
static HBITMAP bitmap(int size, COLORREF color, DWORD** output = nullptr) {
    BITMAPINFO info{};
    info.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth = size;
    info.bmiHeader.biHeight = -size;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    void* pixels{};
    HBITMAP image = CreateDIBSection(nullptr, &info, DIB_RGB_COLORS, &pixels, nullptr, 0);
    if (image) {
        auto* data = static_cast<DWORD*>(pixels);
        for (int i = 0; i < size * size; ++i) data[i] = color;
        if (output) *output = data;
    }
    return image;
}
static HICON icon(DWORD color) {
    HBITMAP image = bitmap(16, color);
    BYTE andBits[32]{};
    HBITMAP mask = CreateBitmap(16, 16, 1, 1, andBits);
    ICONINFO info{TRUE, 0, 0, mask, image};
    HICON resultIcon = CreateIconIndirect(&info);
    DeleteObject(mask);
    DeleteObject(image);
    return resultIcon;
}
static int index(int command) {
    const auto position = tb(TB_COMMANDTOINDEX, command);
    TBBUTTON button{};
    if (position < 0 || !tb(TB_GETBUTTON, position, reinterpret_cast<LPARAM>(&button))) return -1;
    return button.iBitmap;
}
static DWORD render(HIMAGELIST list, int image, int size, bool hash) {
    DWORD* pixels{};
    const HBITMAP canvas = bitmap(size, 0x00804020, &pixels);
    const HDC dc = CreateCompatibleDC(nullptr);
    const HGDIOBJ old = SelectObject(dc, canvas);
    expect(image >= 0 && ImageList_Draw(list, image, dc, 0, 0, ILD_NORMAL));
    GdiFlush();
    DWORD value = pixels[(size / 2) * size + size / 2] & 0x00ffffff;
    if (hash) {
        value = 2166136261u;
        for (int i = 0; i < size * size; ++i) value = (value ^ (pixels[i] & 0x00ffffff)) * 16777619u;
    }
    SelectObject(dc, old);
    DeleteDC(dc);
    DeleteObject(canvas);
    return value;
}
static bool near_color(DWORD value, DWORD expected) {
    for (int shift = 0; shift <= 16; shift += 8) {
        const int difference = int((value >> shift) & 255) - int((expected >> shift) & 255);
        if (difference < -3 || difference > 3) return false;
    }
    return true;
}
static int visibility_mode() {
    wchar_t mode[20]{};
    GetEnvironmentVariableW(L"NOTEX_TOOLBAR_VISIBILITY", mode, 20);
    return !std::wcscmp(mode, L"all") ? 2 : !std::wcscmp(mode, L"selected") ? 1 : 0;
}
static void check_visibility() {
    const int mode = visibility_mode();
    const auto hidden = [](int command) { return tb(TB_ISBUTTONHIDDEN, command) != 0; };
    const auto separator = [](int position) {
        TBBUTTON button{};
        expect(tb(TB_GETBUTTON, position, reinterpret_cast<LPARAM>(&button)));
        expect(button.fsStyle & BTNS_SEP);
        return (button.fsState & TBSTATE_HIDDEN) != 0;
    };
    expect(hidden(100) == (mode != 0));
    expect(hidden(101) == (mode == 2));
    expect(separator(7) == (mode != 0));
    expect(separator(41) == (mode != 0));
    expect(hidden(actions[0]._cmdID) == (mode != 0));
    expect(hidden(actions[1]._cmdID) == (mode == 2));
}
static DWORD verify(int choice, bool dark, int modernIndex, int bitmapIndex, int count) {
    check_visibility();
    expect(npp(NPPM_GETTOOLBARICONSETCHOICE) == choice);
    expect(tb(TB_BUTTONCOUNT) == count);
    auto disabled = reinterpret_cast<HIMAGELIST>(tb(TB_GETDISABLEDIMAGELIST));
    expect(choice == 4 ? disabled == nullptr : ImageList_GetImageCount(disabled) == 34);
    auto list = reinterpret_cast<HIMAGELIST>(tb(TB_GETIMAGELIST));
    int width = 0, height = 0;
    const UINT dpi = GetDpiForWindow(toolbar);
    const int size = MulDiv((choice == 1 || choice == 3) ? 32 : 16, dpi, 96);
    expect(ImageList_GetIconSize(list, &width, &height) && width == size && height == size);
    expect(index(actions[0]._cmdID) == modernIndex && index(actions[1]._cmdID) == bitmapIndex);
    const DWORD modernColor = render(list, modernIndex, size, false);
    const DWORD legacyColor = render(list, bitmapIndex, size, false);

    expect(near_color(modernColor, choice == 4 ? 0x00ffff00u : dark ? 0x0000ff00u : 0x00ff0000u));
    expect(near_color(legacyColor, 0x000000ffu));
    return render(list, index(100), size, true);
}
static void verify_custom_icons(int modern, int legacy, int count, bool loadCustom) {
    if (!loadCustom) {
        verify(4, false, modern, legacy, count);
        return;
    }
    const auto custom = [&](int choice, bool dark) {
        verify(choice, dark, modern, legacy, count);
        const auto normal = reinterpret_cast<HIMAGELIST>(tb(TB_GETIMAGELIST));
        const auto disabled = reinterpret_cast<HIMAGELIST>(tb(TB_GETDISABLEDIMAGELIST));
        int size = 0, height = 0;
        expect(ImageList_GetIconSize(normal, &size, &height));
        expect(near_color(render(normal, 0, size, false), 0x00b43ac9));
        expect(near_color(render(normal, 2, size, false), 0x0017c489));
        expect(near_color(render(disabled, 2, size, false), 0x00ca6a3e));
        expect(!near_color(render(disabled, 0, size, false), 0x00133ea2));
        expect(render(normal, 1, size, true) != render(normal, 0, size, true));
    };
    custom(0, false);
    choose_icon_set(9178, 1);
    custom(1, false);
    choose_icon_set(9107, 0);
    custom(0, true);
    choose_icon_set(9180, 3);
    custom(3, true);
    choose_icon_set(9181, 0);
    custom(0, true);
    choose_icon_set(9181, 0);
}
static bool enabled(UINT command) {
    return tb(TB_ISBUTTONENABLED, command) != 0;
}
static void verify_enabled_states() {
    const HWND editor = host._scintillaMainHandle;
    expect(!enabled(102) && !enabled(106));
    expect(!enabled(200) && !enabled(201));
    expect(!enabled(44035) && !enabled(44036));
    expect(enabled(900) && !enabled(901) && !enabled(902) && !enabled(904));
    npp(WM_COMMAND, 900);
    expect(!enabled(900) && enabled(901));
    SendMessageW(editor, WM_CHAR, 'x', 1);
    expect(enabled(102) && enabled(106) && enabled(200) && !enabled(201));
    npp(WM_COMMAND, 901);
    expect(enabled(900) && !enabled(901) && enabled(902) && enabled(903) && enabled(904));
    SendMessageW(editor, SCI_UNDO, 0, 0);
    expect(!enabled(102) && !enabled(106) && !enabled(200) && enabled(201));
    npp(WM_COMMAND, 407);
    expect(enabled(44035) && enabled(44036));
}
static void action() {}
static void CALLBACK finish_popup(HWND, UINT, UINT_PTR timer, DWORD) {
    KillTimer(nullptr, timer);
    GUITHREADINFO info{sizeof(GUITHREADINFO)};
    if (GetGUIThreadInfo(GetCurrentThreadId(), &info)) {
        popupSeen = (info.flags & GUI_POPUPMENUMODE) != 0;
    }
    if (popupSeen) EndMenu();
}
static void verify_chevron() {
    popupSeen = false;
    expect(MoveWindow(host._nppHandle, 0, 0, 460, 460, TRUE));
    REBARBANDINFOW band{};
    band.cbSize = sizeof(band);
    band.fMask = RBBIM_CHEVRONLOCATION;
    expect(SendMessageW(rebar, RB_GETBANDINFOW, 0, reinterpret_cast<LPARAM>(&band)));
    expect(band.rcChevronLocation.right > band.rcChevronLocation.left);
    const auto timer = SetTimer(nullptr, 0, 70, finish_popup);
    expect(timer != 0);
    SendMessageW(rebar, RB_PUSHCHEVRON, 0, 0);
    KillTimer(nullptr, timer);
    expect(popupSeen);
}
static void verify_symbols_dropdown() {
    RECT rect{};
    expect(tb(TB_GETRECT, 44019, reinterpret_cast<LPARAM>(&rect)));
    const HWND editor = host._scintillaMainHandle;
    const auto original = SendMessageW(editor, SCI_GETVIEWWS, 0, 0);
    const auto body = MAKELPARAM(rect.left + 6, (rect.top + rect.bottom) / 2);
    const auto arrow = MAKELPARAM(rect.right - 2, (rect.top + rect.bottom) / 2);
    tb(WM_LBUTTONDOWN, MK_LBUTTON, body);
    tb(WM_LBUTTONUP, 0, body);
    expect(SendMessageW(editor, SCI_GETVIEWWS, 0, 0) != original);
    tb(WM_LBUTTONDOWN, MK_LBUTTON, body);
    tb(WM_LBUTTONUP, 0, body);
    expect(SendMessageW(editor, SCI_GETVIEWWS, 0, 0) == original);

    for (const bool rightClick : {false, true}) {
        popupSeen = false;
        const auto timer = SetTimer(nullptr, 0, 70, finish_popup);
        expect(timer != 0);
        if (rightClick) {
            tb(WM_RBUTTONDOWN, MK_RBUTTON, body);
            tb(WM_RBUTTONUP, 0, body);
        } else {
            tb(WM_LBUTTONDOWN, MK_LBUTTON, arrow);
            tb(WM_LBUTTONUP, 0, arrow);
        }
        KillTimer(nullptr, timer);
        expect(popupSeen);
        expect(SendMessageW(editor, SCI_GETVIEWWS, 0, 0) == original);
    }
}
static void click_zoom() {
    expect(MoveWindow(host._nppHandle, 0, 0, 1250, 600, TRUE));
    RECT rect{};
    expect(tb(TB_GETRECT, 44023, reinterpret_cast<LPARAM>(&rect)));
    const auto position = MAKELPARAM((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
    const HWND editor = host._scintillaMainHandle;
    const auto before = SendMessageW(editor, SCI_GETZOOM, 0, 0);
    tb(WM_LBUTTONDOWN, MK_LBUTTON, position);
    tb(WM_LBUTTONUP, 0, position);
    expect(SendMessageW(editor, SCI_GETZOOM, 0, 0) == before + 1);
}
static void CALLBACK run(HWND, UINT, UINT_PTR timer, DWORD) {
    KillTimer(nullptr, timer);
    wchar_t log[MAX_PATH]{};
    GetEnvironmentVariableW(L"NOTEX_TOOLBAR_LOG", log, MAX_PATH);
    result = _wfopen(log, L"wb");
    if (!result) {
        PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
        return;
    }
    rebar = FindWindowExW(host._nppHandle, nullptr, REBARCLASSNAMEW, nullptr);
    toolbar = FindWindowExW(rebar, nullptr, TOOLBARCLASSNAMEW, nullptr);
    expect(toolbar != nullptr);
    const auto count = static_cast<int>(tb(TB_BUTTONCOUNT));
    const auto modern = index(actions[0]._cmdID);
    const auto legacy = index(actions[1]._cmdID);
    expect(count == 44 && modern == 32 && legacy == 33);
    expect(index(100) == 0 && index(106) == 3 && index(105) == 4 && index(110) == 5);
    expect(index(44023) == 14 && index(900) == 27 && index(904) == 31);
    const bool restart = GetEnvironmentVariableW(L"NOTEX_TOOLBAR_RESTART", nullptr, 0) > 0;
    wchar_t custom[20]{};
    GetEnvironmentVariableW(L"NOTEX_TOOLBAR_CUSTOM", custom, 20);
    if (*custom) {
        verify_custom_icons(modern, legacy, count, std::wcscmp(custom, L"ignored") != 0);
    } else {
        verify(restart ? 4 : 3, false, modern, legacy, count);
    }
    if (!restart && !*custom) {
        choose_icon_set(9177, 0);
        const auto outlined = verify(0, false, modern, legacy, count);
        choose_icon_set(9179, 2);
        const auto filled = verify(2, false, modern, legacy, count);
        expect(outlined != filled);
        choose_icon_set(9107, 1);
        verify(1, true, modern, legacy, count);
        choose_icon_set(9179, 2);
        const auto dark = verify(2, true, modern, legacy, count);
        expect(dark != filled);
        choose_icon_set(9178, 1);
        verify(1, true, modern, legacy, count);
        choose_icon_set(9106, 2);
        verify(2, false, modern, legacy, count);
        choose_icon_set(9181, 4);
        verify(4, false, modern, legacy, count);
        choose_icon_set(9181, 4);
        if (visibility_mode() != 2) {
            click_zoom();
            verify_symbols_dropdown();
            verify_chevron();
            verify_enabled_states();
        }
    }
    if (good) std::fprintf(result, "PASS\n");
    std::fclose(result);
    PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
}
extern "C" BOOL isUnicode() { return TRUE; }
extern "C" void setInfo(NppData value) { host = value; }
extern "C" const wchar_t* getName() { return L"Native Toolbar Fixture"; }
extern "C" FuncItem* getFuncsArray(int* count) {
    *count = 2;
    std::wcscpy(actions[0]._itemName, L"Modern Fixture Icon");
    std::wcscpy(actions[1]._itemName, L"Legacy Fixture Bitmap");
    for (auto& item : actions) item._pFunc = action;
    return actions;
}
extern "C" void beNotified(SCNotification* notification) {
    if (notification->nmhdr.code == NPPN_TOOLBARICONSETCHANGED) {
        ++iconSetNotices;
        notifiedIconSet = notification->nmhdr.idFrom;
        validIconSetNotice = validIconSetNotice &&
            notification->nmhdr.hwndFrom == host._nppHandle &&
            notifiedIconSet <= 4 &&
            npp(NPPM_GETTOOLBARICONSETCHOICE) == static_cast<LRESULT>(notifiedIconSet);
    }
    if (notification->nmhdr.code == NPPN_TBMODIFICATION) {
        const auto light = icon(0xffff0000);
        const auto dark = icon(0xff00ff00);
        const auto legacy = bitmap(16, 0xff0000ff);
        const auto standard = bitmap(16, 0xffffff00);
        toolbarIconsWithDarkMode modernIcons{standard, light, dark};
        toolbarIcons oldIcons{legacy, nullptr};
        npp(NPPM_ADDTOOLBARICON_FORDARKMODE, actions[0]._cmdID, reinterpret_cast<LPARAM>(&modernIcons));
        npp(NPPM_ADDTOOLBARICON_DEPRECATED, actions[1]._cmdID, reinterpret_cast<LPARAM>(&oldIcons));
        DestroyIcon(light);
        DestroyIcon(dark);
        DeleteObject(legacy);
        DeleteObject(standard);
    }
    if (notification->nmhdr.code == NPPN_READY) SetTimer(nullptr, 0, 30, run);
}
extern "C" LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }



