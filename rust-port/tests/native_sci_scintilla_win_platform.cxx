// PlatWin.cxx for the editor window's oracle (native_sci_scintilla_win_oracle.cxx),
// included unchanged so that the answers about DPI can be replaced as
// `test_support::override_dpi` does for the Rust port. Only the cursor over the margin uses
// Direct2D in it, and is drawn without unless a test wants the original Direct2D.

#define LoadD2D NotexWinCursorD2D
#include "scintilla/win32/PlatWin.cxx"
#undef LoadD2D

extern "C" int notex_win_real_surfaces() noexcept;

namespace Scintilla::Internal {

bool LoadD2D() noexcept;
bool NotexWinCursorD2D() noexcept { return notex_win_real_surfaces() && LoadD2D(); }

namespace {

UINT fakeDpi = 0;
int fakeScale = 0;
UINT WINAPI FakeGetDpiForWindow(HWND) { return fakeDpi; }
BOOL WINAPI FakeAreDpiAwarenessContextsEqual(DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT) { return fakeScale != 0; }
HRESULT WINAPI FakeGetScaleFactorForMonitor(HMONITOR, DEVICE_SCALE_FACTOR *scale) {
	*scale = static_cast<DEVICE_SCALE_FACTOR>(fakeScale);
	return fakeScale > 0 ? S_OK : E_FAIL;
}

}

// 0 leaves an answer to the system.
extern "C" void notex_win_oracle_override_dpi(UINT windowDpi, int scalePercent) {
	ReleaseLibrary(hDLLShcore);
	LoadDpiForWindow();
	fakeDpi = windowDpi;
	fakeScale = scalePercent;
	if (fakeDpi)
		fnGetDpiForWindow = FakeGetDpiForWindow;
	if (fakeScale) {
		fnAreDpiAwarenessContextsEqual = FakeAreDpiAwarenessContextsEqual;
		fnGetScaleFactorForMonitor = FakeGetScaleFactorForMonitor;
	}
}

extern "C" HCURSOR notex_win_oracle_reverse_arrow_cursor(UINT dpi) { return LoadReverseArrowCursor(dpi); }

}
