#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <cstdio>
#include <cwchar>
#include "PluginInterface.h"
#include "Docking.h"
#include "dockingResource.h"

static constexpr int panelCount = 5;
static constexpr const wchar_t* module = L"DockFixture.dll";
static constexpr const wchar_t* names[panelCount] = {
    L"Dock Alpha", L"Dock Beta", L"Float Gamma", L"Float Delta", L"Closed Epsilon"
};

static NppData host{};
static FuncItem actions[panelCount + 1]{};
static HWND panels[panelCount]{};
static bool veto[panelCount]{};
static bool good = true;
static FILE* result{};
static wchar_t phase[24]{};
static int groupStep{};

static void expect(bool condition, int line) {
    if (!condition) {
        std::fprintf(result, "FAIL %d\n", line);
        good = false;
    }
}
#define check(value) expect((value), __LINE__)

static LRESULT npp(UINT message, WPARAM w = 0, LPARAM l = 0) {
    return SendMessageW(host._nppHandle, message, w, l);
}

static HWND lookup(const wchar_t* title) {
    return reinterpret_cast<HWND>(npp(NPPM_DMMGETPLUGINHWNDBYNAME,
        reinterpret_cast<WPARAM>(title), reinterpret_cast<LPARAM>(L"dOCKfIXTURE.DLL")));
}

static INT_PTR CALLBACK dialog(HWND window, UINT message, WPARAM w, LPARAM l) {
    if (message == WM_INITDIALOG) {
        SetWindowLongPtrW(window, DWLP_USER, l);
        return TRUE;
    }
    if (message != WM_NOTIFY || !l)
        return FALSE;
    const auto* notice = reinterpret_cast<const NMHDR*>(l);
    const auto index = GetWindowLongPtrW(window, DWLP_USER);
    const auto code = LOWORD(notice->code);
    if (code == DMN_DOCK || code == DMN_FLOAT || code == DMN_CLOSE) {
        check(notice->hwndFrom == host._nppHandle);
        check(notice->idFrom == 0 && w == 0);
        if (code == DMN_DOCK || code == DMN_FLOAT)
            std::fprintf(result, "Placement %lld %u %u\n",
                static_cast<long long>(index), code, HIWORD(notice->code));
    }
    if (code == DMN_CLOSE) {
        SetWindowLongPtrW(window, DWLP_MSGRESULT, veto[index] ? 1 : 0);
        return TRUE;
    }
    return FALSE;
}

template <int Index> static void showPanel() {
    if (!panels[Index]) {
        struct alignas(DWORD) Template {
            DLGTEMPLATE dialog{};
            WORD menu{}, windowClass{}, title{};
        } definition;
        definition.dialog.style = WS_CHILD | DS_CONTROL;
        definition.dialog.cx = 120;
        definition.dialog.cy = 65;
        panels[Index] = CreateDialogIndirectParamW(GetModuleHandleW(nullptr), &definition.dialog,
            host._nppHandle, dialog, Index);
        check(panels[Index] != nullptr);
        DockedWidgetData registration{};
        registration.hClient = panels[Index];
        registration.pszName = names[Index];
        registration.dlgID = Index;
        registration.uMask = DWS_DF_CONT_LEFT;
        registration.pszModuleName = module;
        check(npp(NPPM_DMMREGASDCKDLG, 0, reinterpret_cast<LPARAM>(&registration)) != 0);
        std::fprintf(result, "Registered %d\n", Index);
    }
    check(npp(NPPM_DMMSHOW, 0, reinterpret_cast<LPARAM>(panels[Index])) != 0);
}

static HWND frame(int index) { return GetParent(panels[index]); }
static bool visible(int index) { return panels[index] && IsWindowVisible(panels[index]); }
static void visibility();
static HWND activeCaption(HWND parent) {
    return FindWindowExW(parent, nullptr, L"Static", names[0]);
}

static LPARAM relativePoint(HWND window, POINT point) {
    ScreenToClient(window, &point);
    return MAKELPARAM(point.x, point.y);
}

static POINT vacantPoint() {
    RECT owner{};
    GetWindowRect(host._nppHandle, &owner);
    // Drop outside the owner, so no DPI-dependent dock edge or existing
    // floating frame can accidentally turn this detach test into a merge.
    POINT point{owner.right + 128, owner.bottom + 128};
    for (int attempt = 0; attempt < panelCount + 1; ++attempt) {
        bool occupied = false;
        for (int panel = 0; panel < panelCount; ++panel) {
            if (!panels[panel] || !IsWindowVisible(frame(panel))) continue;
            RECT bounds{};
            GetWindowRect(frame(panel), &bounds);
            if (PtInRect(&bounds, point)) occupied = true;
        }
        if (!occupied) return point;
        point.x += 128;
        point.y += 128;
    }
    check(false);
    return point;
}

static void verifyGroup() {
    const HWND originalDock = frame(0);
    HWND caption = activeCaption(originalDock);
    check(caption && frame(1) == originalDock);
    if (!caption)
        return;
    const POINT center = vacantPoint();
    SendMessageW(caption, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM(5, 5));
    SendMessageW(caption, WM_LBUTTONUP, 0, relativePoint(caption, center));
}

static bool continueGroup() {
    if (groupStep == 0) {
        ++groupStep;
        verifyGroup();
        return true;
    }
    if (groupStep == 1) {
        ++groupStep;
        const HWND floating = frame(0);
        check(floating && frame(1) == floating && GetWindow(floating, GW_OWNER) == host._nppHandle);
        check(visible(0) && !visible(1));
        check(lookup(names[0]) == panels[0] && lookup(names[1]) == panels[1]);
        SendMessageW(floating, WM_NCLBUTTONDBLCLK, HTCAPTION, 0);
        return true;
    }
    if (groupStep == 2) {
        ++groupStep;
        visibility();
        const HWND caption = activeCaption(frame(0));
        check(caption != nullptr);
        SendMessageW(caption, WM_LBUTTONDBLCLK, MK_LBUTTON, MAKELPARAM(5, 5));
        return true;
    }
    if (groupStep == 3) {
        ++groupStep;
        const HWND floating = frame(0);
        check(floating && frame(1) == floating && GetWindow(floating, GW_OWNER) == host._nppHandle);
        check(visible(0) && !visible(1));
        SendMessageW(floating, WM_NCLBUTTONDBLCLK, HTCAPTION, 0);
        return true;
    }
    visibility();
    return false;
}

static HWND tabs(int panel) { return FindWindowExW(frame(panel), nullptr, WC_TABCONTROLW, nullptr); }
static int tabIndex(HWND control, const wchar_t* name) {
    for (int index = 0; index < TabCtrl_GetItemCount(control); ++index) {
        wchar_t label[128]{};
        TCITEMW item{};
        item.mask = TCIF_TEXT;
        item.pszText = label;
        item.cchTextMax = 128;
        SendMessageW(control, TCM_GETITEMW, index, reinterpret_cast<LPARAM>(&item));
        if (!std::wcscmp(label, name)) return index;
    }
    return -1;
}

static POINT tabPoint(HWND control, int index) {
    RECT bounds{};
    check(index >= 0 && TabCtrl_GetItemRect(control, index, &bounds));
    POINT point{(bounds.left + bounds.right) / 2, (bounds.top + bounds.bottom) / 2};
    ClientToScreen(control, &point);
    return point;
}

static void dragTab(int panel, POINT destination, bool cancel = false) {
    const HWND control = tabs(panel);
    check(control != nullptr);
    if (!control) return;
    SetForegroundWindow(GetAncestor(control, GA_ROOT));
    const POINT origin = tabPoint(control, tabIndex(control, names[panel]));
    SendMessageW(control, WM_LBUTTONDOWN, MK_LBUTTON, relativePoint(control, origin));
    SendMessageW(control, WM_MOUSEMOVE, MK_LBUTTON, relativePoint(control, destination));
    if (GetWindowLongW(frame(panel), GWL_STYLE) & WS_CHILD) {
        RECT tabBounds{}, statusBounds{};
        const HWND status = FindWindowExW(host._nppHandle, nullptr, STATUSCLASSNAMEW, nullptr);
        check(status && GetWindowRect(control, &tabBounds) && GetWindowRect(status, &statusBounds));
        check(tabBounds.bottom <= statusBounds.top);
    }
    if (cancel) SendMessageW(control, WM_KEYDOWN, VK_ESCAPE, 0);
    SendMessageW(control, WM_LBUTTONUP, 0, relativePoint(control, destination));
}

static POINT captionPoint(HWND group) {
    RECT bounds{};
    check(GetWindowRect(group, &bounds));
    return POINT{bounds.left + 30, bounds.top + 40};
}

static void tabFinalState() {
    check(frame(0) == frame(1) && frame(0) != frame(2));
    check(frame(2) == frame(3));
    check(tabIndex(tabs(0), names[0]) == 0 && tabIndex(tabs(0), names[1]) == 1);
    check(visible(1) && !visible(0));
    check(visible(2) && !visible(3));
    check(lookup(names[0]) == panels[0] && lookup(names[1]) == panels[1]);
    check(!panels[4]);
}

static bool continueTabs() {
    switch (groupStep++) {
    case 0:
        visibility();
        {
            const int previous = tabIndex(tabs(0), names[0]);
            dragTab(0, tabPoint(tabs(0), previous == 0 ? 1 : 0));
            check(tabIndex(tabs(0), names[0]) != previous);
            if (tabIndex(tabs(0), names[0]) != 0) dragTab(0, tabPoint(tabs(0), 0));
        }
        check(tabIndex(tabs(0), names[0]) == 0);
        dragTab(0, tabPoint(tabs(0), 1), true);
        check(tabIndex(tabs(0), names[0]) == 0);
        SetWindowPos(frame(2), HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        dragTab(0, captionPoint(frame(2)));
        return true;
    case 1:
        check(frame(0) == frame(2) && frame(0) == frame(3) && frame(0) != frame(1));
        check(visible(0) && visible(1));
        check(lookup(names[0]) == panels[0]);
        dragTab(0, captionPoint(frame(1)));
        return true;
    case 2: {
        check(frame(0) == frame(1) && frame(0) != frame(2));
        dragTab(1, vacantPoint());
        return true;
    }
    case 3:
        check(frame(0) != frame(1) && frame(1) != frame(2));
        check(GetWindow(frame(1), GW_OWNER) == host._nppHandle);
        check(visible(0) && visible(1));
        dragTab(1, captionPoint(frame(0)));
        return true;
    case 4:
        check(frame(0) == frame(1));
        dragTab(0, tabPoint(tabs(0), tabIndex(tabs(0), names[1])));
        dragTab(1, tabPoint(tabs(0), tabIndex(tabs(0), names[0])));
        tabFinalState();
        {
            RECT client{};
            GetClientRect(host._nppHandle, &client);
            POINT bottom{client.right / 2, client.bottom - 2};
            ClientToScreen(host._nppHandle, &bottom);
            dragTab(1, bottom);
        }
        return true;
    case 5: {
        check(frame(0) != frame(1) && (GetWindowLongW(frame(1), GWL_STYLE) & WS_CHILD));
        RECT dock{}, status{};
        const HWND bar = FindWindowExW(host._nppHandle, nullptr, STATUSCLASSNAMEW, nullptr);
        check(GetWindowRect(frame(1), &dock) && GetWindowRect(bar, &status));
        check(dock.bottom <= status.top);
        const HWND caption = FindWindowExW(frame(1), nullptr, L"Static", names[1]);
        check(caption != nullptr);
        const POINT target = captionPoint(frame(0));
        SendMessageW(caption, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM(5, 5));
        SendMessageW(caption, WM_LBUTTONUP, 0, relativePoint(caption, target));
        return true;
    }
    case 6:
        tabFinalState();
        return false;
    }
    return false;
}

static BOOL CALLBACK findProjectTree(HWND window, LPARAM data) {
    wchar_t name[64]{};
    GetClassNameW(window, name, 64);
    if (GetDlgCtrlID(window) == 701 && !std::wcscmp(name, WC_TREEVIEWW)) {
        *reinterpret_cast<HWND*>(data) = window;
        return FALSE;
    }
    return TRUE;
}

static BOOL CALLBACK findDocumentList(HWND window, LPARAM data) {
    wchar_t kind[64]{}, title[64]{};
    GetClassNameW(window, kind, 64);
    GetWindowTextW(window, title, 64);
    if (!std::wcscmp(kind, WC_LISTVIEWW) && !std::wcscmp(title, L"Document List")) {
        *reinterpret_cast<HWND*>(data) = window;
        return FALSE;
    }
    return TRUE;
}

static bool verifyColumns(bool restart) {
    npp(WM_COMMAND, 44070);
    HWND listing{};
    EnumChildWindows(host._nppHandle, findDocumentList, reinterpret_cast<LPARAM>(&listing));
    check(listing != nullptr);
    if (!listing) return false;
    if (!restart && groupStep++ == 0) {
        int order[]{2, 0, 1};
        check(ListView_SetColumnOrderArray(listing, 3, order));
        check(ListView_SetColumnWidth(listing, 2, 149));
        HDITEMW item{};
        item.mask = HDI_ORDER | HDI_WIDTH;
        item.iOrder = 0;
        item.cxy = 149;
        NMHEADERW event{};
        event.hdr = NMHDR{ListView_GetHeader(listing), 0, HDN_ENDDRAG};
        event.iItem = 2;
        event.pitem = &item;
        SendMessageW(listing, WM_NOTIFY, 0, reinterpret_cast<LPARAM>(&event));
        event.hdr.code = HDN_ENDTRACKW;
        SendMessageW(listing, WM_NOTIFY, 0, reinterpret_cast<LPARAM>(&event));
        return true;
    }
    int order[3]{};
    check(ListView_GetColumnOrderArray(listing, 3, order));
    check(order[0] == 2 && order[1] == 0 && order[2] == 1);
    check(ListView_GetColumnWidth(listing, 2) == 149);
    return false;
}

static void verifyProjectDrag(bool restart) {
    npp(WM_COMMAND, 44081);
    HWND tree{};
    EnumChildWindows(host._nppHandle, findProjectTree, reinterpret_cast<LPARAM>(&tree));
    check(tree != nullptr);
    if (!tree) return;
    const HWND panel = GetParent(tree);
    auto project = TreeView_GetChild(tree, TreeView_GetRoot(tree));
    check(project != nullptr);
    if (restart) {
        check(TreeView_GetChild(tree, TreeView_GetChild(tree, project)) != nullptr);
        return;
    }
    TreeView_Expand(tree, project, TVE_EXPAND);
    const auto source = TreeView_GetChild(tree, project);
    const auto target = TreeView_GetNextSibling(tree, source);
    TreeView_Expand(tree, source, TVE_EXPAND);
    const auto child = TreeView_GetChild(tree, source);
    const auto begin = [&](HTREEITEM item) {
        NMTREEVIEWW event{};
        event.hdr = NMHDR{tree, 701, TVN_BEGINDRAGW};
        event.itemNew.hItem = item;
        SendMessageW(panel, WM_NOTIFY, 701, reinterpret_cast<LPARAM>(&event));
        check(GetCapture() == panel);
    };
    const auto point = [&](HTREEITEM item) {
        RECT bounds{};
        check(TreeView_GetItemRect(tree, item, &bounds, TRUE));
        POINT location{bounds.left + 5, (bounds.top + bounds.bottom) / 2};
        MapWindowPoints(tree, panel, &location, 1);
        return MAKELPARAM(location.x, location.y);
    };
    const LPARAM destination = point(target);
    begin(source);
    SendMessageW(panel, WM_MOUSEMOVE, MK_LBUTTON, destination);
    SendMessageW(panel, WM_COMMAND, IDCANCEL, 0);
    SendMessageW(panel, WM_LBUTTONUP, 0, destination);
    check(TreeView_GetParent(tree, source) == project);
    begin(source);
    SendMessageW(panel, WM_LBUTTONUP, 0, point(child));
    check(TreeView_GetParent(tree, source) == project);
    begin(source);
    SendMessageW(panel, WM_MOUSEMOVE, MK_LBUTTON, destination);
    SendMessageW(panel, WM_LBUTTONUP, 0, destination);
    project = TreeView_GetChild(tree, TreeView_GetRoot(tree));
    const auto moved = TreeView_GetChild(tree, TreeView_GetChild(tree, project));
    check(moved && TreeView_GetChild(tree, moved));
    check((TreeView_GetItemState(tree, moved, TVIS_EXPANDED) & TVIS_EXPANDED) != 0);
    SendMessageW(panel, WM_COMMAND, 713, 0);
}

static bool continueGroupMerge() {
    if (groupStep++ == 0) {
        visibility();
        const HWND caption = activeCaption(frame(0));
        const POINT target = captionPoint(frame(2));
        SendMessageW(caption, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM(5, 5));
        SendMessageW(caption, WM_LBUTTONUP, 0, relativePoint(caption, target));
        return true;
    }
    check(frame(0) == frame(1) && frame(0) == frame(2) && frame(0) == frame(3));
    check(GetWindow(frame(0), GW_OWNER) == host._nppHandle);
    check(visible(0) && !visible(1) && !visible(2) && !visible(3));
    for (int index = 0; index < 4; ++index) check(lookup(names[index]) == panels[index]);
    return false;
}

static void visibility() {
    if (!std::wcscmp(phase, L"skip")) {
        for (int i = 0; i < panelCount; ++i)
            check(!panels[i]);
        return;
    }
    for (int i = 0; i < panelCount - 1; ++i)
        check(panels[i] && lookup(names[i]) == panels[i]);
    check(panels[4] == nullptr);
    check(lookup(L"dOCK aLPHA") == panels[0]);
    check(frame(0) && frame(0) == frame(1));
    check(frame(2) && frame(2) == frame(3) && frame(2) != frame(0));
    check(GetWindow(frame(2), GW_OWNER) == host._nppHandle);
    check(visible(0) && !visible(1));
    check(!visible(2) && visible(3));
    RECT right{}, floating{};
    check(GetWindowRect(frame(0), &right));
    check(GetWindowRect(frame(2), &floating));
    const UINT dpi = GetDpiForWindow(frame(0));
    const int rightWidth = !std::wcscmp(phase, L"upgrade") ? 281 : 263;
    check(right.right - right.left == MulDiv(rightWidth, dpi, 96));
    check(floating.left == 240 && floating.top == 180);
    const UINT floatDpi = GetDpiForWindow(frame(2));
    check(floating.right - floating.left == MulDiv(360, floatDpi, 96));
    check(floating.bottom - floating.top == MulDiv(246, floatDpi, 96));
}

static void verify() {
    if (!std::wcscmp(phase, L"columns-drag") || !std::wcscmp(phase, L"columns-restart")) {
        if (verifyColumns(!std::wcscmp(phase, L"columns-restart"))) {
            PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
            return;
        }
    } else if (!std::wcscmp(phase, L"tab-transient")) {
        if (groupStep++ == 0) {
            showPanel<0>();
            showPanel<1>();
            PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
            return;
        }
        check(frame(0) == frame(1));
        const int previous = tabIndex(tabs(0), names[0]);
        dragTab(0, tabPoint(tabs(0), previous == 0 ? 1 : 0));
        check(tabIndex(tabs(0), names[0]) != previous);
    } else if (!std::wcscmp(phase, L"group-merge")) {
        if (good && continueGroupMerge()) {
            PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
            return;
        }
    } else if (!std::wcscmp(phase, L"project-drag") || !std::wcscmp(phase, L"project-restart")) {
        verifyProjectDrag(!std::wcscmp(phase, L"project-restart"));
    } else if (!std::wcscmp(phase, L"tab-drag")) {
        if (good && continueTabs()) {
            PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
            return;
        }
    } else if (!std::wcscmp(phase, L"tab-restart")) {
        tabFinalState();
    } else if (!std::wcscmp(phase, L"group")) {
        if (groupStep == 0)
            visibility();
        if (good && continueGroup()) {
            PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
            return;
        }
    } else {
        visibility();
    }
    if (!std::wcscmp(phase, L"legacy") && good) {
        const HWND button = GetDlgItem(frame(0), 1);
        check(button != nullptr);
        veto[0] = true;
        SendMessageW(frame(0), WM_COMMAND, 1, reinterpret_cast<LPARAM>(button));
        check(visible(0) && !visible(1));
        veto[0] = false;
        SendMessageW(frame(0), WM_COMMAND, 1, reinterpret_cast<LPARAM>(button));
        check(!visible(0) && visible(1));
        check(npp(NPPM_DMMSHOW, 0, reinterpret_cast<LPARAM>(panels[0])) != 0);
        check(visible(0) && !visible(1));
        check(npp(NPPM_DMMVIEWOTHERTAB, 0, reinterpret_cast<LPARAM>(names[1])) != 0);
        check(!visible(0) && visible(1));
        check(npp(NPPM_DMMVIEWOTHERTAB, 0, reinterpret_cast<LPARAM>(names[0])) != 0);
        check(visible(0) && !visible(1));
    }
    std::fputs(good ? "PASS\n" : "FAILED\n", result);
    std::fflush(result);
    PostMessageW(host._nppHandle, WM_CLOSE, 0, 0);
}

static constexpr PFUNCPLUGINCMD callbacks[] = {
    showPanel<0>, showPanel<1>, showPanel<2>, showPanel<3>, showPanel<4>, verify
};

extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) const wchar_t* getName() { return L"Dock Test Fixture"; }
extern "C" __declspec(dllexport) void setInfo(NppData data) {
    host = data;
    wchar_t path[32768]{};
    GetEnvironmentVariableW(L"NOTEX_DOCK_FIXTURE_LOG", path, 32768);
    GetEnvironmentVariableW(L"NOTEX_DOCK_FIXTURE_PHASE", phase, 24);
    result = _wfopen(path, L"wt");
    if (!result)
        return;
    for (int i = 0; i < panelCount + 1; ++i) {
        std::wcscpy(actions[i]._itemName, i < panelCount ? names[i] : L"Verify");
        actions[i]._pFunc = callbacks[i];
    }
}
extern "C" __declspec(dllexport) FuncItem* getFuncsArray(int* count) {
    *count = panelCount + 1;
    return actions;
}
extern "C" __declspec(dllexport) void beNotified(SCNotification* notice) {
    if (notice->nmhdr.code == NPPN_READY)
        PostMessageW(host._nppHandle, WM_COMMAND, actions[panelCount]._cmdID, 0);
    if (notice->nmhdr.code == NPPN_SHUTDOWN && result) {
        std::fclose(result);
        result = nullptr;
    }
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }
