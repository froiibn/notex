#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <cstring>
#include <cwchar>
#include <string>
#include <vector>
#include "PluginInterface.h"

static NppData host{};
static FuncItem commands[1]{};

static std::wstring environment(const wchar_t* name)
{
	const auto size = GetEnvironmentVariableW(name, nullptr, 0);
	std::wstring value(size, L'\0');
	if (size)
		value.resize(GetEnvironmentVariableW(name, value.data(), size));
	return value;
}

static void sendDrop()
{
	const auto first = environment(L"NOTEX_TEST_DROP_FIRST");
	const auto second = environment(L"NOTEX_TEST_DROP_SECOND");
	if (first.empty()) return;

	std::vector<wchar_t> names(first.begin(), first.end());
	names.push_back(L'\0');
	if (!second.empty())
	{
		names.insert(names.end(), second.begin(), second.end());
		names.push_back(L'\0');
	}
	names.push_back(L'\0');

	POINT point{12, 12};
	MapWindowPoints(host._scintillaSecondHandle, host._nppHandle, &point, 1);
	const auto handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT,
		sizeof(DROPFILES) + names.size() * sizeof(wchar_t));
	if (!handle) return;
	auto* packet = static_cast<DROPFILES*>(GlobalLock(handle));
	if (!packet)
	{
		GlobalFree(handle);
		return;
	}
	packet->pFiles = sizeof(DROPFILES);
	packet->pt = point;
	packet->fWide = TRUE;
	std::memcpy(packet + 1, names.data(), names.size() * sizeof(wchar_t));
	GlobalUnlock(handle);
	if (!PostMessageW(host._nppHandle, WM_DROPFILES, reinterpret_cast<WPARAM>(handle), 0))
		GlobalFree(handle);
}

extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) const wchar_t* getName() { return L"Shell Drop Fixture"; }
extern "C" __declspec(dllexport) void setInfo(NppData data) { host = data; }
extern "C" __declspec(dllexport) FuncItem* getFuncsArray(int* count)
{
	std::wcscpy(commands[0]._itemName, L"Drop test paths");
	commands[0]._pFunc = sendDrop;
	*count = 1;
	return commands;
}
extern "C" __declspec(dllexport) void beNotified(SCNotification* event)
{
	if (event->nmhdr.code == NPPN_READY)
		SetPropW(host._nppHandle, L"notex.TestShellDropReady", reinterpret_cast<HANDLE>(1));
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return 0; }
