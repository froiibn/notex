// The system of the editor window's oracle (native_sci_scintilla_win_oracle.cxx), included
// before everything else by the build. The functions of Windows that depend on the user's
// session or change it are renamed by macros to functions of
// tests/sci_scintilla_win_oracle_reference.rs, which the Rust port calls as well: the
// keyboard, the input method, the clipboard, timers, the mouse, the user's settings and
// OLE. The originals' text stays as it is.
#ifndef NATIVE_SCI_SCINTILLA_WIN_SYSTEM_H
#define NATIVE_SCI_SCINTILLA_WIN_SYSTEM_H

// Everything that the originals include of the system, before the names change.
#include <cstddef>
#include <cstdlib>
#include <cstdint>
#include <cassert>
#include <cstring>
#include <cstdio>
#include <cstdarg>
#include <ctime>
#include <cmath>
#include <climits>

#include <stdexcept>
#include <new>
#include <utility>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <map>
#include <set>
#include <optional>
#include <algorithm>
#include <iterator>
#include <functional>
#include <forward_list>
#include <memory>
#include <numeric>
#include <chrono>
#include <mutex>
#include <atomic>
#include <thread>
#include <future>

#if !defined(NOMINMAX)
#define NOMINMAX
#endif
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#undef WINVER
#define WINVER 0x0A00
#define WIN32_LEAN_AND_MEAN 1
#include <windows.h>
#include <imm.h>
#include <commctrl.h>
#include <richedit.h>
#include <windowsx.h>
// Not zmouse.h, which has no guard against a second time and uses none of these.
#include <shellscalingapi.h>
#include <ole2.h>
#include <wrl.h>
#include <d2d1_1.h>
#include <d3d11_1.h>
#include <dwrite_1.h>

extern "C" {

// A line of the log: a name, numbers and text.
void notex_win_log(const char *name, const double *values, size_t count, const char *text, size_t length) noexcept;
// The same, and the result that the script gives to this call; 0 unless it says otherwise.
int64_t notex_win_ask(const char *name, const double *values, size_t count, const char *text, size_t length) noexcept;

SHORT WINAPI notex_win_get_key_state(int key);
HKL WINAPI notex_win_get_keyboard_layout(DWORD thread);
int WINAPI notex_win_get_locale_info_a(LCID locale, LCTYPE kind, LPSTR data, int length);

HIMC WINAPI notex_win_imm_get_context(HWND hwnd);
BOOL WINAPI notex_win_imm_release_context(HWND hwnd, HIMC himc);
LONG WINAPI notex_win_imm_get_composition_string(HIMC himc, DWORD index, LPVOID buffer, DWORD length);
BOOL WINAPI notex_win_imm_set_composition_string(HIMC himc, DWORD index, LPVOID comp, DWORD compLength, LPVOID read, DWORD readLength);
BOOL WINAPI notex_win_imm_set_composition_window(HIMC himc, LPCOMPOSITIONFORM form);
BOOL WINAPI notex_win_imm_set_candidate_window(HIMC himc, LPCANDIDATEFORM form);
BOOL WINAPI notex_win_imm_set_composition_font(HIMC himc, LPLOGFONTW font);
BOOL WINAPI notex_win_imm_notify_ime(HIMC himc, DWORD action, DWORD index, DWORD value);
LRESULT WINAPI notex_win_imm_escape(HKL hkl, HIMC himc, UINT escape, LPVOID data);

UINT WINAPI notex_win_register_clipboard_format(LPCWSTR name);
BOOL WINAPI notex_win_is_clipboard_format_available(UINT format);
BOOL WINAPI notex_win_open_clipboard(HWND hwnd);
BOOL WINAPI notex_win_close_clipboard();
BOOL WINAPI notex_win_empty_clipboard();
HANDLE WINAPI notex_win_get_clipboard_data(UINT format);
HANDLE WINAPI notex_win_set_clipboard_data(UINT format, HANDLE data);
void WINAPI notex_win_sleep(DWORD milliseconds);

UINT_PTR WINAPI notex_win_set_timer(HWND hwnd, UINT_PTR id, UINT elapse, TIMERPROC function);
UINT_PTR WINAPI notex_win_set_coalescable_timer(HWND hwnd, UINT_PTR id, UINT elapse, TIMERPROC function, ULONG tolerance);
BOOL WINAPI notex_win_kill_timer(HWND hwnd, UINT_PTR id);
DWORD WINAPI notex_win_get_tick_count();
LONG WINAPI notex_win_get_message_time();
DWORD WINAPI notex_win_msg_wait_for_multiple_objects(DWORD count, const HANDLE *handles, BOOL all, DWORD milliseconds, DWORD mask);

BOOL WINAPI notex_win_track_mouse_event(LPTRACKMOUSEEVENT event);
HCURSOR WINAPI notex_win_set_cursor(HCURSOR cursor);
BOOL WINAPI notex_win_get_cursor_pos(LPPOINT point);
BOOL WINAPI notex_win_track_popup_menu(HMENU menu, UINT flags, int x, int y, int reserved, HWND hwnd, const RECT *rc);
BOOL WINAPI notex_win_system_parameters_info(UINT action, UINT parameter, PVOID value, UINT winIni);
UINT WINAPI notex_win_get_caret_blink_time();
void WINAPI notex_win_notify_win_event(DWORD event, HWND hwnd, LONG object, LONG child);
LRESULT WINAPI notex_win_def_window_proc(HWND hwnd, UINT message, WPARAM wParam, LPARAM lParam);

HRESULT WINAPI notex_win_ole_initialize(LPVOID reserved);
void WINAPI notex_win_ole_uninitialize();
HRESULT WINAPI notex_win_register_drag_drop(HWND hwnd, LPDROPTARGET target);
HRESULT WINAPI notex_win_revoke_drag_drop(HWND hwnd);
HRESULT WINAPI notex_win_do_drag_drop(LPDATAOBJECT data, LPDROPSOURCE source, DWORD allowed, LPDWORD effect);
HRESULT WINAPI notex_win_clsid_from_prog_id(LPCOLESTR name, LPCLSID classId);
HRESULT WINAPI notex_win_co_create_instance(REFCLSID classId, LPUNKNOWN outer, DWORD context, REFIID iid, LPVOID *object);

// In native_sci_scintilla_win_oracle.cxx.
FARPROC WINAPI notex_win_get_proc_address(HMODULE module, LPCSTR name);

}

// std::call_once does not work in an executable that rustc links with MinGW, see
// native_sci_run_threads.h. The harness clears what was called.
extern bool notexWinPrepared;
namespace std {
inline void NotexCallOnce(once_flag &, void (*function)() noexcept) {
	if (!notexWinPrepared) {
		notexWinPrepared = true;
		function();
	}
}
}

#define SetCursor notex_win_set_cursor
#define GetCursorPos notex_win_get_cursor_pos
#define TrackPopupMenu notex_win_track_popup_menu

// The window itself; the list box and the platform layer keep the system's own.
#ifdef NOTEX_WIN_ORACLE_WINDOW
#define call_once NotexCallOnce
#define GetKeyState notex_win_get_key_state
#define GetKeyboardLayout notex_win_get_keyboard_layout
#define GetLocaleInfoA notex_win_get_locale_info_a
#define ImmGetContext notex_win_imm_get_context
#define ImmReleaseContext notex_win_imm_release_context
#define ImmGetCompositionStringW notex_win_imm_get_composition_string
#define ImmSetCompositionStringW notex_win_imm_set_composition_string
#define ImmSetCompositionWindow notex_win_imm_set_composition_window
#define ImmSetCandidateWindow notex_win_imm_set_candidate_window
#define ImmSetCompositionFontW notex_win_imm_set_composition_font
#define ImmNotifyIME notex_win_imm_notify_ime
#define ImmEscapeW notex_win_imm_escape
#define RegisterClipboardFormatW notex_win_register_clipboard_format
#define IsClipboardFormatAvailable notex_win_is_clipboard_format_available
#define OpenClipboard notex_win_open_clipboard
#define CloseClipboard notex_win_close_clipboard
#define EmptyClipboard notex_win_empty_clipboard
#define GetClipboardData notex_win_get_clipboard_data
#define SetClipboardData notex_win_set_clipboard_data
#define Sleep notex_win_sleep
#define SetTimer notex_win_set_timer
#define KillTimer notex_win_kill_timer
#define GetProcAddress notex_win_get_proc_address
#define GetTickCount notex_win_get_tick_count
#define GetMessageTime notex_win_get_message_time
#define MsgWaitForMultipleObjects notex_win_msg_wait_for_multiple_objects
#define TrackMouseEvent notex_win_track_mouse_event
#undef SystemParametersInfo
#define SystemParametersInfo notex_win_system_parameters_info
#define GetCaretBlinkTime notex_win_get_caret_blink_time
#define NotifyWinEvent notex_win_notify_win_event
#undef DefWindowProc
#define DefWindowProc notex_win_def_window_proc
#define OleInitialize notex_win_ole_initialize
#define OleUninitialize notex_win_ole_uninitialize
#define RegisterDragDrop notex_win_register_drag_drop
#define RevokeDragDrop notex_win_revoke_drag_drop
#define DoDragDrop notex_win_do_drag_drop
#define CLSIDFromProgID notex_win_clsid_from_prog_id
#define CoCreateInstance notex_win_co_create_instance
#endif

#endif
