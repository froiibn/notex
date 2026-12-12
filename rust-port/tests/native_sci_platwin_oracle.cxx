// Oracle for the Rust port of the window side of Scintilla's Win32 platform layer
// (src/sci/win32). The originals PlatWin.cxx and ListBox.cxx are included here unchanged,
// so that this file can also reach what they keep to themselves; the build renames their
// namespace. Each run reads a script of integers, reals and text, drives real windows and
// returns a log of doubles. tests/sci_platwin_oracle_reference.rs runs the same scripts on
// the Rust port and compares the logs bit for bit. Keep the sides in step.
//
// The position of the mouse, the monitors and the user's cursor settings can be replaced
// by the script, because a test must not move the user's mouse and the PC may have one
// monitor. The system functions are renamed by macros for that; the originals' text stays
// as it is. The surfaces record their calls and draw plain rectangles in place of text and
// images, so that the copying of an item to the window can be compared by its pixels.
//
// Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include <cstddef>
#include <cstdlib>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <cstdarg>
#include <ctime>
#include <cmath>
#include <climits>

#include <utility>
#include <string>
#include <string_view>
#include <vector>
#include <map>
#include <optional>
#include <algorithm>
#include <iterator>
#include <memory>
#include <mutex>

#if !defined(NOMINMAX)
#define NOMINMAX
#endif
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#undef WINVER
#define WINVER 0x0A00
#define WIN32_LEAN_AND_MEAN 1
#include <windows.h>
#include <commctrl.h>
#include <richedit.h>
#include <windowsx.h>
#include <shellscalingapi.h>
#include <wrl.h>
#include <d2d1_1.h>
#include <d3d11_1.h>
#include <dwrite_1.h>

#include "scintilla/include/ScintillaTypes.h"
#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/XPM.h"
#include "scintilla/src/UniConversion.h"
#include "scintilla/src/DBCS.h"

// Answers in place of the system's.
namespace {

struct FakeMonitor {
	RECT bounds;
	RECT work;
};

struct FakeScreen {
	std::optional<POINT> cursor;
	std::vector<FakeMonitor> monitors;
	bool settings = false;
	std::map<std::wstring, DWORD> values;
};
FakeScreen screen;
// Calls of RedrawWindow without a window, which redraw the desktop.
int desktopRedraws = 0;

}

static BOOL WINAPI NotexGetCursorPos(LPPOINT pt) {
	if (screen.cursor) {
		*pt = *screen.cursor;
		return TRUE;
	}
	return ::GetCursorPos(pt);
}

static HMONITOR WINAPI NotexMonitorFromRect(LPCRECT rc, DWORD flags) {
	if (screen.monitors.empty())
		return ::MonitorFromRect(rc, flags);
	size_t best = 0;
	int64_t highest = INT64_MIN;
	for (size_t i = 0; i < screen.monitors.size(); i++) {
		const RECT &bounds = screen.monitors[i].bounds;
		const int64_t width = static_cast<int64_t>(std::min(rc->right, bounds.right)) - std::max(rc->left, bounds.left);
		const int64_t height = static_cast<int64_t>(std::min(rc->bottom, bounds.bottom)) - std::max(rc->top, bounds.top);
		const int64_t score = (width > 0 && height > 0) ? width * height : std::min<int64_t>(width, 0) + std::min<int64_t>(height, 0) - 1;
		if (score > highest) {
			highest = score;
			best = i;
		}
	}
	return reinterpret_cast<HMONITOR>(best + 1);
}

static HMONITOR WINAPI NotexMonitorFromPoint(POINT pt, DWORD flags) {
	if (screen.monitors.empty())
		return ::MonitorFromPoint(pt, flags);
	const RECT rc { pt.x, pt.y, pt.x + 1, pt.y + 1 };
	return NotexMonitorFromRect(&rc, flags);
}

static BOOL WINAPI NotexGetMonitorInfo(HMONITOR monitor, LPMONITORINFO mi) {
	if (screen.monitors.empty())
		return ::GetMonitorInfoW(monitor, mi);
	const size_t index = reinterpret_cast<size_t>(monitor) - 1;
	if (index >= screen.monitors.size())
		return FALSE;
	mi->rcMonitor = screen.monitors[index].bounds;
	mi->rcWork = screen.monitors[index].work;
	return TRUE;
}

static LSTATUS WINAPI NotexRegQueryValueExW(HKEY key, LPCWSTR name, LPDWORD reserved, LPDWORD type, LPBYTE data, LPDWORD size) {
	if (!screen.settings)
		return ::RegQueryValueExW(key, name, reserved, type, data, size);
	const auto found = screen.values.find(name);
	if (found == screen.values.end())
		return ERROR_FILE_NOT_FOUND;
	*type = REG_DWORD;
	memcpy(data, &found->second, sizeof(DWORD));
	*size = sizeof(DWORD);
	return ERROR_SUCCESS;
}

static BOOL WINAPI NotexRedrawWindow(HWND hWnd, const RECT *rc, HRGN region, UINT flags) {
	if (!hWnd) {
		desktopRedraws++;
		return TRUE;
	}
	return ::RedrawWindow(hWnd, rc, region, flags);
}

#define GetCursorPos NotexGetCursorPos
#define MonitorFromRect NotexMonitorFromRect
#define MonitorFromPoint NotexMonitorFromPoint
#undef GetMonitorInfo
#define GetMonitorInfo NotexGetMonitorInfo
#define RegQueryValueExW NotexRegQueryValueExW
#define RedrawWindow NotexRedrawWindow

#include "scintilla/win32/PlatWin.cxx"
#include "scintilla/win32/ListBox.cxx"

#undef GetCursorPos
#undef MonitorFromRect
#undef MonitorFromPoint
#undef GetMonitorInfo
#undef RegQueryValueExW
#undef RedrawWindow

namespace Scintilla::Internal {

// The original function, from ScintillaWin.cxx.
#include "notex_platwin_code_page.inc"

}

namespace {

std::vector<double> logValues;

void L(double v) { logValues.push_back(v); }
void LI(int64_t v) { logValues.push_back(static_cast<double>(v)); }
void LRect(PRectangle rc) { L(rc.left); L(rc.top); L(rc.right); L(rc.bottom); }
void LRect(RECT rc) { LI(rc.left); LI(rc.top); LI(rc.right); LI(rc.bottom); }
void LColour(ColourRGBA c) { L(static_cast<double>(static_cast<uint32_t>(c.AsInteger()))); }
void LText(std::string_view t) {
	LI(static_cast<int64_t>(t.size()));
	for (const unsigned char c : t)
		LI(c);
}

uint32_t Fnv(const void *data, size_t length, uint32_t hash = 2166136261U) {
	const unsigned char *bytes = static_cast<const unsigned char *>(data);
	for (size_t i = 0; i < length; i++) {
		hash ^= bytes[i];
		hash *= 16777619U;
	}
	return hash;
}

// Reads a script: integers, reals and text, each consumed in order.
struct Script {
	const int64_t *ints;
	size_t nInts;
	const double *reals;
	size_t nReals;
	const char *text;
	size_t nText;
	size_t iInt = 0;
	size_t iReal = 0;
	size_t iText = 0;
	int64_t I() { return iInt < nInts ? ints[iInt++] : 0; }
	int Int() { return static_cast<int>(I()); }
	bool B() { return I() != 0; }
	double R() { return iReal < nReals ? reals[iReal++] : 0.0; }
	Point Pt() { const double x = R(); const double y = R(); return Point(x, y); }
	PRectangle Rect() { const double l = R(); const double t = R(); const double r = R(); const double b = R(); return PRectangle(l, t, r, b); }
	RECT WinRect() { RECT rc; rc.left = Int(); rc.top = Int(); rc.right = Int(); rc.bottom = Int(); return rc; }
	HWND Window() { return reinterpret_cast<HWND>(static_cast<intptr_t>(I())); }
	ColourRGBA Colour() { return ColourRGBA(static_cast<int>(I())); }
	std::optional<ColourRGBA> ColourOptional() { if (B()) return Colour(); return {}; }
	// Text of a length given by the next integer.
	std::string T() {
		const size_t length = static_cast<size_t>(I());
		const std::string_view sv(text + iText, std::min(length, nText - iText));
		iText += sv.size();
		return std::string(sv);
	}
};

// Fonts and surfaces.

struct OracleFont : public FontWin {
	int height;
	CharacterSet characterSet;
	OracleFont(int height_, CharacterSet characterSet_) : height(height_), characterSet(characterSet_) {}
	HFONT HFont() const noexcept override {
		LOGFONTW lf {};
		lf.lfHeight = -height;
		return ::CreateFontIndirectW(&lf);
	}
	std::unique_ptr<FontWin> Duplicate() const override { return std::make_unique<OracleFont>(height, characterSet); }
	CharacterSet GetCharacterSet() const noexcept override { return characterSet; }
};

// A font of another platform.
struct ForeignFont : public Font {
};

const OracleFont *Oracle(const Font *font) { return static_cast<const OracleFont *>(font); }
double FontSize(const Font *font) { return font ? Oracle(font)->height : 10; }
void LFont(const Font *font) { LI(font ? Oracle(font)->height : 0); LI(font ? static_cast<int>(Oracle(font)->characterSet) : -1); }

// Direct2D. A target is an object with a table of methods made here; only the methods
// that the originals use do something.
struct D2DAnswers {
	bool load = false;
	bool create = true;
	bool bind = true;
	bool end = true;
};
D2DAnswers d2d;

struct FakeTarget {
	void *const *methods;
	LONG references;
	HDC dc;
};

void STDMETHODCALLTYPE Unexpected(FakeTarget *) { abort(); }
ULONG STDMETHODCALLTYPE TargetAddRef(FakeTarget *target) { return ++target->references; }
ULONG STDMETHODCALLTYPE TargetRelease(FakeTarget *target) {
	const ULONG references = --target->references;
	if (references == 0) {
		L(604);
		delete target;
	}
	return references;
}
void STDMETHODCALLTYPE TargetBeginDraw(FakeTarget *) { L(601); }
HRESULT STDMETHODCALLTYPE TargetEndDraw(FakeTarget *, D2D1_TAG *, D2D1_TAG *) { L(602); return d2d.end ? S_OK : E_FAIL; }
HRESULT STDMETHODCALLTYPE TargetBindDC(FakeTarget *target, const HDC hDC, const RECT *rc) {
	L(603); LI(hDC != nullptr); LRect(*rc);
	target->dc = hDC;
	return d2d.bind ? S_OK : E_FAIL;
}

void *const *TargetMethods() {
	constexpr size_t beginDraw = 48;	// Of ID2D1RenderTarget
	constexpr size_t bindDC = 57;	// The only one of ID2D1DCRenderTarget
	static void *methods[bindDC + 1];
	if (!methods[0]) {
		std::fill(std::begin(methods), std::end(methods), reinterpret_cast<void *>(Unexpected));
		methods[1] = reinterpret_cast<void *>(TargetAddRef);
		methods[2] = reinterpret_cast<void *>(TargetRelease);
		methods[beginDraw] = reinterpret_cast<void *>(TargetBeginDraw);
		methods[beginDraw + 1] = reinterpret_cast<void *>(TargetEndDraw);
		methods[bindDC] = reinterpret_cast<void *>(TargetBindDC);
	}
	return methods;
}

int liveSurfaces = 0;

// Each call is logged with a code; those the list box does not make log -1.
class OracleSurface : public Surface {
	HDC dc {};
	Technology technology;
	static void Unexpected() { L(-1); }
	void Fill(PRectangle rc, COLORREF colour) const {
		if (dc) {
			const RECT rcw = RectFromPRectangle(rc);
			const HBRUSH brush = ::CreateSolidBrush(colour & 0xffffff);
			::FillRect(dc, &rcw, brush);
			::DeleteObject(brush);
		}
	}
public:
	explicit OracleSurface(Technology technology_) : technology(technology_) { liveSurfaces++; }
	~OracleSurface() noexcept override { L(699); liveSurfaces--; }
	void Init(WindowID wid) override { L(610); LI(wid != nullptr); }
	void Init(SurfaceID sid, WindowID wid) override {
		L(611); LI(sid != nullptr); LI(wid != nullptr);
		dc = technology == Technology::Default ? static_cast<HDC>(sid) : static_cast<FakeTarget *>(sid)->dc;
	}
	std::unique_ptr<Surface> AllocatePixMap(int, int) override { Unexpected(); return {}; }
	void SetMode(SurfaceMode mode) override { L(612); LI(mode.codePage); LI(mode.bidiR2L); }
	void Release() noexcept override { Unexpected(); }
	int SupportsFeature(Supports) noexcept override { Unexpected(); return 1; }
	bool Initialised() override { Unexpected(); return true; }
	int LogPixelsY() override { Unexpected(); return 96; }
	int PixelDivisions() override { Unexpected(); return 1; }
	int DeviceHeightFont(int points) override { Unexpected(); return points; }
	void LineDraw(Point, Point, Stroke) override { Unexpected(); }
	void PolyLine(const Point *, size_t, Stroke) override { Unexpected(); }
	void Polygon(const Point *, size_t, FillStroke) override { Unexpected(); }
	void RectangleDraw(PRectangle, FillStroke) override { Unexpected(); }
	void RectangleFrame(PRectangle, Stroke) override { Unexpected(); }
	void FillRectangle(PRectangle rc, Scintilla::Internal::Fill fill) override {
		L(613); LRect(rc); LColour(fill.colour);
		Fill(rc, fill.colour.OpaqueRGB());
	}
	void FillRectangleAligned(PRectangle, Scintilla::Internal::Fill) override { Unexpected(); }
	void FillRectangle(PRectangle, Surface &) override { Unexpected(); }
	void RoundedRectangle(PRectangle, FillStroke) override { Unexpected(); }
	void AlphaRectangle(PRectangle, XYPOSITION, FillStroke) override { Unexpected(); }
	void GradientRectangle(PRectangle, const std::vector<ColourStop> &, GradientOptions) override { Unexpected(); }
	void DrawRGBAImage(PRectangle rc, int width, int height, const unsigned char *pixelsImage) override {
		L(614); LRect(rc); LI(width); LI(height);
		const uint32_t hash = Fnv(pixelsImage, static_cast<size_t>(width) * height * 4);
		LI(hash);
		Fill(rc, hash);
	}
	void Ellipse(PRectangle, FillStroke) override { Unexpected(); }
	void Stadium(PRectangle, FillStroke, Ends) override { Unexpected(); }
	void Copy(PRectangle, Point, Surface &) override { Unexpected(); }
	std::unique_ptr<IScreenLineLayout> Layout(const IScreenLine *) override { Unexpected(); return {}; }

	void DrawTextNoClip(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextClipped(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override {
		L(615); LRect(rc); LFont(font_); L(ybase); LText(text); LColour(fore); LColour(back);
		double x = rc.left;
		for (const unsigned char c : text) {
			Fill(PRectangle(x, rc.top, std::min(rc.right, x + 1 + (c & 1)), rc.bottom), fore.OpaqueRGB());
			x += 3;
		}
	}
	void DrawTextTransparent(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA) override { Unexpected(); }
	void MeasureWidths(const Font *, std::string_view, XYPOSITION *) override { Unexpected(); }
	XYPOSITION WidthText(const Font *font_, std::string_view text) override {
		L(616); LFont(font_); LText(text);
		double width = 0;
		for (const unsigned char c : text)
			width += FontSize(font_) * (0.375 + (c & 7) * 0.0625);
		return width;
	}
	void DrawTextNoClipUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextClippedUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextTransparentUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA) override { Unexpected(); }
	void MeasureWidthsUTF8(const Font *, std::string_view, XYPOSITION *) override { Unexpected(); }
	XYPOSITION WidthTextUTF8(const Font *, std::string_view) override { Unexpected(); return 0; }

	XYPOSITION Ascent(const Font *font_) override { L(617); LFont(font_); return FontSize(font_) * 0.8125; }
	XYPOSITION Descent(const Font *) override { Unexpected(); return 0; }
	XYPOSITION InternalLeading(const Font *) override { Unexpected(); return 0; }
	XYPOSITION Height(const Font *) override { Unexpected(); return 0; }
	XYPOSITION AverageCharWidth(const Font *font_) override { L(618); LFont(font_); return FontSize(font_) * 0.53125; }

	void SetClip(PRectangle) override { Unexpected(); }
	void PopClip() override { Unexpected(); }
	void FlushCachedState() override { Unexpected(); }
	void FlushDrawing() override { Unexpected(); }
};

// DPI answers.
UINT fakeDpi = 0;
int fakeScale = 0;
UINT WINAPI FakeGetDpiForWindow(HWND) { return fakeDpi; }
BOOL WINAPI FakeAreDpiAwarenessContextsEqual(DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT) { return fakeScale != 0; }
HRESULT WINAPI FakeGetScaleFactorForMonitor(HMONITOR, DEVICE_SCALE_FACTOR *scale) {
	*scale = static_cast<DEVICE_SCALE_FACTOR>(fakeScale);
	return fakeScale > 0 ? S_OK : E_FAIL;
}

}

namespace Scintilla::Internal {

namespace {

// Look the DPI functions up again, then replace or remove some.
void OverrideDpi(Script &s) {
	ReleaseLibrary(hDLLShcore);
	LoadDpiForWindow();
	fakeDpi = s.Int();
	fakeScale = s.Int();
	const int missing = s.Int();
	if (fakeDpi)
		fnGetDpiForWindow = FakeGetDpiForWindow;
	if (fakeScale) {
		fnAreDpiAwarenessContextsEqual = FakeAreDpiAwarenessContextsEqual;
		fnGetScaleFactorForMonitor = FakeGetScaleFactorForMonitor;
	}
	if (missing & 1)
		fnGetDpiForWindow = nullptr;
	if (missing & 2)
		fnGetDpiForMonitor = nullptr;
	if (missing & 4)
		fnGetSystemMetricsForDpi = nullptr;
	if (missing & 8)
		fnAdjustWindowRectExForDpi = nullptr;
	if (missing & 16)
		fnAreDpiAwarenessContextsEqual = nullptr;
	if (missing & 32)
		fnSetThreadDpiAwarenessContext = nullptr;
}

void LogGdiBitMap(const GDIBitMap &bm, const DWORD *pixels) {
	LI(static_cast<bool>(bm)); LI(bm.DC() != nullptr); LI(pixels != nullptr);
	if (bm) {
		const HBITMAP selected = static_cast<HBITMAP>(::GetCurrentObject(bm.DC(), OBJ_BITMAP));
		DIBSECTION section {};
		LI(::GetObject(selected, sizeof(section), &section));
		LI(section.dsBm.bmWidth); LI(section.dsBm.bmHeight); LI(section.dsBm.bmWidthBytes); LI(section.dsBm.bmBitsPixel);
		LI(section.dsBmih.biSize); LI(section.dsBmih.biWidth); LI(section.dsBmih.biHeight); LI(section.dsBmih.biCompression);
		for (const DWORD field : section.dsBitfields)
			LI(field);
		LI(section.dsBm.bmBits == pixels);
	}
}

void LogCursor(HCURSOR cursor) {
	LI(cursor != nullptr);
	ICONINFO info {};
	if (!cursor || !::GetIconInfo(cursor, &info))
		return;
	LI(info.fIcon); LI(info.xHotspot); LI(info.yHotspot);
	HDC hdc = ::CreateCompatibleDC({});
	for (const HBITMAP hbm : { info.hbmMask, info.hbmColor }) {
		BITMAP bitmap {};
		LI(::GetObject(hbm, sizeof(bitmap), &bitmap));
		LI(bitmap.bmWidth); LI(bitmap.bmHeight); LI(bitmap.bmBitsPixel);
		BITMAPINFO bi {};
		bi.bmiHeader.biSize = sizeof(bi.bmiHeader);
		bi.bmiHeader.biWidth = bitmap.bmWidth;
		bi.bmiHeader.biHeight = -bitmap.bmHeight;
		bi.bmiHeader.biPlanes = 1;
		bi.bmiHeader.biBitCount = 32;
		std::vector<DWORD> pixels(static_cast<size_t>(bitmap.bmWidth) * bitmap.bmHeight);
		LI(::GetDIBits(hdc, hbm, 0, bitmap.bmHeight, pixels.data(), &bi, DIB_RGB_COLORS));
		LI(std::count_if(pixels.begin(), pixels.end(), [](DWORD pixel) { return pixel != 0; }));
		LI(Fnv(pixels.data(), pixels.size() * sizeof(DWORD)));
		::DeleteObject(hbm);
	}
	::DeleteDC(hdc);
	::DestroyCursor(cursor);
}

}

std::unique_ptr<Surface> Surface::Allocate(Technology technology) {
	L(600); LI(static_cast<int>(technology));
	return std::make_unique<OracleSurface>(technology);
}

bool LoadD2D() noexcept { return d2d.load; }
void ReleaseD2D() noexcept {}
HRESULT CreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES *properties, DCRenderTarget &dcRT) noexcept {
	L(605); L(properties->dpiX); LI(properties->dpiX == properties->dpiY);
	LI(properties->type == D2D1_RENDER_TARGET_TYPE_DEFAULT && properties->pixelFormat.format == DXGI_FORMAT_B8G8R8A8_UNORM
		&& properties->pixelFormat.alphaMode == D2D1_ALPHA_MODE_PREMULTIPLIED);
	if (!d2d.create)
		return E_FAIL;
	dcRT.Attach(reinterpret_cast<ID2D1DCRenderTarget *>(new FakeTarget { TargetMethods(), 1, {} }));
	return S_OK;
}
// Only the cursor needs these, and it is drawn without Direct2D here.
BrushSolid BrushSolidCreate(ID2D1RenderTarget *, COLORREF) noexcept { abort(); }
Geometry GeometryCreate() noexcept { abort(); }
GeometrySink GeometrySinkCreate(ID2D1PathGeometry *) noexcept { abort(); }

}

namespace {

void ScreenFromScript(Script &s) {
	screen = {};
	if (s.B())
		screen.cursor = POINT { s.Int(), s.Int() };
	const int monitors = s.Int();
	for (int i = 0; i < monitors; i++) {
		const RECT bounds = s.WinRect();
		const RECT work = s.WinRect();
		screen.monitors.push_back({ bounds, work });
	}
	screen.settings = s.B();
	if (screen.settings) {
		for (const wchar_t *name : { L"CursorBaseSize", L"CursorType", L"CursorColor" }) {
			if (s.B())
				screen.values[name] = static_cast<DWORD>(s.I());
		}
	}
}

// 1: the list box.
class ListRun : public IListBoxDelegate {
public:
	Script &s;
	HWND hwndParent {};
	Window parent;
	std::unique_ptr<ListBox> lb = ListBox::Allocate();
	// What to do at the next notification.
	int action = 0;

	explicit ListRun(Script &s_) : s(s_) {}

	HWND Outer() const { return static_cast<HWND>(lb->GetID()); }
	HWND Inner() const { return lb->Created() ? ::GetWindow(Outer(), GW_CHILD) : HWND {}; }

	void ListNotify(ListBoxEvent *plbe) override {
		L(700); LI(static_cast<int>(plbe->event)); LI(lb->GetSelection()); LText(lb->GetValue(lb->GetSelection()));
		const int now = std::exchange(action, 0);
		switch (now) {
		case 1: lb->Destroy(); break;
		case 2: lb->SetList("refilled?1 in the?2 middle", ' ', '?'); break;
		case 3: lb->Select(2); break;
		case 4: lb->Clear(); break;
		case 5: lb->Show(false); break;
		case 6: lb->SetPosition(PRectangle(40, 50, 260, 170)); break;
		case 7: lb->SetFont(nullptr); lb->SetDelegate(nullptr); break;
		case 8: lb->Destroy(); lb->Create(parent, 9, Point(5, 6), 14, true, Technology::Default); lb->SetList("made again", ' ', '?'); break;
		default: break;
		}
		L(701);
	}

	// The original reads a rectangle that nothing has set when there is no window.
	void LogPosition() { if (lb->Created()) LRect(lb->GetPosition()); }

	void LogState() {
		const bool window = lb->Created() && ::IsWindow(Outer());
		LI(lb->Created()); LI(window); LI(lb->Length()); LI(lb->GetSelection()); LI(lb->GetVisibleRows());
		if (!window)
			return;
		LRect(lb->GetPosition()); LRect(lb->GetClientPosition());
		LI(GetWindowStyle(Outer())); LI(GetWindowExStyle(Outer())); LI(::GetWindow(Outer(), GW_OWNER) == hwndParent);
		LI(::GetCapture() == Outer()); LI(::GetDpiForWindow(Outer()));
		const HWND inner = Inner();
		LI(inner != nullptr);
		RECT rc {};
		::GetWindowRect(inner, &rc);
		LRect(rc);
		LI(GetWindowStyle(inner)); LI(GetWindowExStyle(inner)); LI(::GetDlgCtrlID(inner));
		LI(::SendMessageW(inner, LB_GETCOUNT, 0, 0)); LI(::SendMessageW(inner, LB_GETCURSEL, 0, 0)); LI(::SendMessageW(inner, LB_GETTOPINDEX, 0, 0));
		LI(::SendMessageW(inner, LB_GETITEMHEIGHT, 0, 0));
		const HFONT font = reinterpret_cast<HFONT>(::SendMessageW(inner, WM_GETFONT, 0, 0));
		LOGFONTW lf {};
		if (font)
			::GetObjectW(font, sizeof(lf), &lf);
		LI(lf.lfHeight);
		RECT update {};
		LI(::GetUpdateRect(Outer(), &update, FALSE)); LRect(update);
		LI(::GetUpdateRect(inner, &update, FALSE)); LRect(update);
	}

	void DrawItem(bool item) {
		// The item is drawn at an offset inside a bitmap with a pattern.
		const int width = s.Int();
		const int height = s.Int();
		DRAWITEMSTRUCT dis {};
		dis.CtlType = ODT_LISTBOX;
		dis.itemID = static_cast<UINT>(s.Int());
		dis.itemAction = s.Int();
		dis.itemState = s.Int();
		dis.rcItem = s.WinRect();
		dis.hwndItem = Inner();
		GDIBitMap bm;
		DWORD *pixels = nullptr;
		bm.Create({}, width, -height, &pixels);
		const size_t count = static_cast<size_t>(width) * height;
		for (size_t i = 0; i < count; i++)
			pixels[i] = static_cast<DWORD>(i * 2654435761U) & 0xffffff;
		dis.hDC = bm.DC();
		if (item)
			LI(::SendMessageW(Outer(), WM_DRAWITEM, 0, reinterpret_cast<LPARAM>(&dis)));
		::GdiFlush();
		LI(Fnv(pixels, count * sizeof(DWORD)));
	}

	void Resize() {
		const bool absolute = s.B();
		const WPARAM hit = s.Int();
		const int dx = s.Int();
		const int dy = s.Int();
		const int moves = s.Int();
		const UINT end = s.B() ? WM_LBUTTONUP : WM_CANCELMODE;
		screen.cursor = POINT { dx, dy };
		LI(::SendMessageW(Outer(), WM_NCLBUTTONDOWN, hit, 0));
		LI(::GetCapture() == Outer());
		for (int i = 0; i < moves; i++) {
			POINT pt { s.Int(), s.Int() };
			if (!absolute) {
				pt.x += dx;
				pt.y += dy;
			}
			screen.cursor = pt;
			LI(::SendMessageW(Outer(), WM_MOUSEMOVE, MK_LBUTTON, 0));
			LogPosition();
		}
		if (s.B()) {
			LI(::SendMessageW(Outer(), end, 0, 0));
			LI(::GetCapture() == Outer());
		}
	}

	void HitTest() {
		// Points relative to a corner of the window.
		const int points = s.Int();
		for (int i = 0; i < points; i++) {
			RECT rc {};
			::GetWindowRect(Outer(), &rc);
			const int corner = s.Int();
			const int x = ((corner & 1) ? rc.right : rc.left) + s.Int();
			const int y = ((corner & 2) ? rc.bottom : rc.top) + s.Int();
			LI(::SendMessageW(Outer(), WM_NCHITTEST, 0, MAKELPARAM(x, y)));
		}
	}

	void Step() {
		switch (s.Int()) {
		case 0: {
			lb->Destroy();
			const int ctrlID = s.Int();
			const Point location = s.Pt();
			const int lineHeight = s.Int();
			const bool unicodeMode = s.B();
			const Technology technology = static_cast<Technology>(s.Int());
			lb->Create(parent, ctrlID, location, lineHeight, unicodeMode, technology);
			break;
		}
		case 1: {
			const int kind = s.Int();
			const int height = s.Int();
			const CharacterSet characterSet = static_cast<CharacterSet>(s.Int());
			const OracleFont font(height, characterSet);
			const ForeignFont foreign;
			const Font *fonts[] = { nullptr, &foreign, &font };
			lb->SetFont(fonts[kind]);
			break;
		}
		case 2: lb->SetAverageCharWidth(s.Int()); break;
		case 3: lb->SetVisibleRows(s.Int()); break;
		case 4: if (lb->Created()) LRect(lb->GetDesiredRect()); break;
		case 5: LI(lb->CaretFromEdge()); break;
		case 6: lb->Clear(); break;
		case 7: lb->Select(s.Int()); break;
		case 8: LText(lb->GetValue(s.Int())); break;
		case 9: {
			const int type = s.Int();
			lb->RegisterImage(type, s.T().c_str());
			break;
		}
		case 10: {
			const int type = s.Int();
			const int width = s.Int();
			const int height = s.Int();
			const std::string pixels = s.T();
			lb->RegisterRGBAImage(type, width, height, reinterpret_cast<const unsigned char *>(pixels.data()));
			break;
		}
		case 11: lb->ClearRegisteredImages(); break;
		case 12: {
			const char separator = static_cast<char>(s.Int());
			const char typesep = static_cast<char>(s.Int());
			lb->SetList(s.T().c_str(), separator, typesep);
			break;
		}
		case 13: {
			ListOptions options;
			options.fore = s.ColourOptional();
			options.back = s.ColourOptional();
			options.foreSelected = s.ColourOptional();
			options.backSelected = s.ColourOptional();
			options.options = static_cast<AutoCompleteOption>(s.Int());
			lb->SetOptions(options);
			break;
		}
		case 14: lb->SetPositionRelative(s.Rect(), &parent); break;
		case 15: lb->SetPosition(s.Rect()); break;
		case 16: lb->Show(s.B()); break;
		case 17: lb->InvalidateAll(); break;
		case 18: lb->InvalidateRectangle(s.Rect()); break;
		case 19: {
			const Point pt = s.Pt();
			if (lb->Created())
				LRect(lb->GetMonitorRect(pt));
			break;
		}
		case 20: lb->Destroy(); break;
		case 21: {
			const bool on = s.B();
			action = s.Int();
			lb->SetDelegate(on ? this : nullptr);
			break;
		}
		case 22: {
			// Any message to the system list box or to the window around it.
			const HWND target = s.B() ? Inner() : Outer();
			const UINT message = s.Int();
			const WPARAM wParam = s.I();
			const LPARAM lParam = s.I();
			LI(::SendMessageW(target, message, wParam, lParam));
			break;
		}
		case 23: HitTest(); break;
		case 24: Resize(); break;
		case 25: {
			// Draw what is invalid now.
			const bool everything = s.B();
			const UINT flags = everything ? RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_ERASE : RDW_UPDATENOW | RDW_ALLCHILDREN;
			LI(::RedrawWindow(Outer(), nullptr, {}, flags));
			break;
		}
		case 26: DrawItem(true); break;
		case 27: {
			MINMAXINFO mmi {};
			LI(::SendMessageW(Outer(), WM_GETMINMAXINFO, 0, reinterpret_cast<LPARAM>(&mmi)));
			LI(mmi.ptMinTrackSize.x); LI(mmi.ptMinTrackSize.y); LI(mmi.ptMaxTrackSize.x); LI(mmi.ptMaxTrackSize.y);
			break;
		}
		case 28: {
			MEASUREITEMSTRUCT mis {};
			LI(::SendMessageW(Outer(), WM_MEASUREITEM, 0, reinterpret_cast<LPARAM>(&mis)));
			LI(mis.itemHeight);
			break;
		}
		case 29: ScreenFromScript(s); break;
		case 30: OverrideDpi(s); break;
		case 31: d2d.load = s.B(); d2d.create = s.B(); d2d.bind = s.B(); d2d.end = s.B(); break;
		case 32: {
			const RECT rc = s.WinRect();
			::SetWindowPos(hwndParent, {}, rc.left, rc.top, rc.right, rc.bottom, SWP_NOZORDER | SWP_NOACTIVATE);
			break;
		}
		case 33: if (lb->Created()) lb->SetPosition(lb->GetDesiredRect()); break;
		case 34: {
			// The way ScintillaBase places the list.
			const Point pt = s.Pt();
			const int width = s.Int();
			if (!lb->Created())
				break;
			PRectangle rcList = lb->GetDesiredRect();
			const int heightAlloced = static_cast<int>(rcList.Height());
			rcList.left = pt.x - lb->CaretFromEdge();
			rcList.top = pt.y;
			rcList.right = rcList.left + width;
			rcList.bottom = rcList.top + heightAlloced;
			lb->SetPositionRelative(rcList, &parent);
			break;
		}
		default: break;
		}
	}

	void Run() {
		hwndParent = s.Window();
		parent = hwndParent;
		const int steps = s.Int();
		for (int i = 0; i < steps; i++) {
			L(800);
			Step();
			LogState();
		}
		lb->Destroy();
		LI(liveSurfaces > 0);
	}
};

// 2: windows.
void RunWindow(Script &s) {
	Window window;
	LRect(window.GetClientPosition()); LI(window.Created());
	window = s.Window();
	Window other;
	other = s.Window();
	const int steps = s.Int();
	for (int i = 0; i < steps; i++) {
		L(801);
		switch (s.Int()) {
		case 0: window.SetPosition(s.Rect()); break;
		case 1: window.SetPositionRelative(s.Rect(), &other); break;
		case 2: LRect(window.GetMonitorRect(s.Pt())); break;
		case 3: window.Show(s.B()); break;
		case 4: {
			::ValidateRect(static_cast<HWND>(window.GetID()), nullptr);
			window.InvalidateRectangle(s.Rect());
			break;
		}
		case 5: window.InvalidateAll(); break;
		case 6: {
			window.SetCursor(static_cast<Window::Cursor>(s.Int()));
			const HCURSOR cursor = ::GetCursor();
			const LPCWSTR names[] = { MAKEINTRESOURCEW(32513), MAKEINTRESOURCEW(32512), MAKEINTRESOURCEW(32516), MAKEINTRESOURCEW(32514),
				MAKEINTRESOURCEW(32644), MAKEINTRESOURCEW(32645), MAKEINTRESOURCEW(32649) };
			for (const LPCWSTR name : names)
				LI(::LoadCursorW({}, name) == cursor);
			break;
		}
		case 7: ScreenFromScript(s); break;
		default: break;
		}
		const HWND hwnd = static_cast<HWND>(window.GetID());
		LRect(window.GetPosition()); LRect(window.GetClientPosition()); LI(::IsWindowVisible(hwnd));
		RECT update {};
		LI(::GetUpdateRect(hwnd, &update, FALSE)); LRect(update);
	}
	const HWND hwnd = static_cast<HWND>(window.GetID());
	window.Destroy();
	LI(window.Created()); LI(::IsWindow(hwnd));
	window.Destroy();
}

// 3: DPI.
void RunDpi(Script &s) {
	const HWND hwnd = s.Window();
	OverrideDpi(s);
	LI(uSystemDPI);
	LI(DpiForWindow(hwnd));
	L(GetDeviceScaleFactorWhenGdiScalingActive(hwnd));
	LI(reinterpret_cast<intptr_t>(MonitorFromWindowHandleScaling(hwnd)));
	const int metrics = s.Int();
	for (int i = 0; i < metrics; i++) {
		const int index = s.Int();
		LI(SystemMetricsForDpi(index, s.Int()));
	}
	const int rectangles = s.Int();
	for (int i = 0; i < rectangles; i++) {
		RECT rc = s.WinRect();
		const DWORD style = static_cast<DWORD>(s.I());
		AdjustWindowRectForDpi(&rc, style, s.Int());
		LRect(rc);
	}
}

// 4: the arrow pointing right.
void RunCursor(Script &s) {
	ScreenFromScript(s);
	d2d.load = false;
	LogCursor(LoadReverseArrowCursor(s.Int()));
}

// 5: bitmaps.
void RunBitMap(Script &s) {
	GDIBitMap bm;
	LogGdiBitMap(bm, nullptr);
	const int steps = s.Int();
	for (int i = 0; i < steps; i++) {
		const int width = s.Int();
		const int height = s.Int();
		DWORD *pixels = nullptr;
		bm.Create({}, width, height, &pixels);
		LogGdiBitMap(bm, pixels);
		if (bm) {
			::SetPixel(bm.DC(), 0, 0, RGB(1, 2, 3));
			::GdiFlush();
			LI(Fnv(pixels, static_cast<size_t>(width) * std::abs(height) * sizeof(DWORD)));
		}
		if (s.B()) {
			const HBITMAP hbm = bm.Extract();
			LI(hbm != nullptr);
			LI(::GetCurrentObject(bm.DC(), OBJ_BITMAP) == hbm);
			LI(bm.Extract() == hbm);
		}
		if (s.B()) {
			bm.Release();
			LogGdiBitMap(bm, nullptr);
		}
	}
}

// 6: small helpers.
void RunHelpers(Script &s) {
	MouseWheelDelta wheelDelta;
	const int wheels = s.Int();
	for (int i = 0; i < wheels; i++) {
		const bool step = wheelDelta.Accumulate(static_cast<WPARAM>(s.I()));
		LI(step);
		if (step || s.B())
			LI(wheelDelta.Actions());
	}
	const int sets = s.Int();
	for (int i = 0; i < sets; i++) {
		const CharacterSet characterSet = static_cast<CharacterSet>(s.Int());
		LI(CodePageFromCharSet(characterSet, static_cast<UINT>(s.Int())));
	}
	const int texts = s.Int();
	for (int i = 0; i < texts; i++) {
		const int codePage = s.Int();
		const std::string text = s.T();
		const TextWide wide(text, codePage);
		LI(wide.tlen);
		for (const wchar_t unit : wide.AsView())
			LI(unit);
	}
	const int rectangles = s.Int();
	for (int i = 0; i < rectangles; i++) {
		const PRectangle prc = s.Rect();
		const RECT rc = RectFromPRectangle(prc);
		LRect(rc); LRect(PRectangleFromRECT(rc));
		const SIZE size = SizeOfRect(rc);
		LI(size.cx); LI(size.cy);
		const POINT pt = POINTFromPoint(Point(prc.left, prc.bottom));
		const Point point = PointFromPOINT(pt);
		LI(pt.x); LI(pt.y); L(point.x); L(point.y);
	}
	for (int i = 0; i < 31; i++)
		LColour(ColourFromSys(i));
}

// 7: the platform's own answers.
void RunPlatform() {
	LColour(Platform::Chrome()); LColour(Platform::ChromeHighlight());
	LText(Platform::DefaultFont()); LI(Platform::DefaultFontSize()); LI(Platform::DoubleClickTime());
}

// 8: a menu, shown until the owner ends it.
void RunMenu(Script &s) {
	Window owner;
	owner = s.Window();
	Menu menu;
	LI(menu.GetID() != nullptr);
	const int menus = s.Int();
	for (int i = 0; i < menus; i++) {
		menu.CreatePopUp();
		const HMENU hmenu = static_cast<HMENU>(menu.GetID());
		LI(::IsMenu(hmenu));
		const int items = s.Int();
		for (int item = 0; item < items; item++)
			::AppendMenuA(hmenu, MF_STRING, 100 + item, "item");
		LI(::GetMenuItemCount(hmenu));
		const Point pt = s.Pt();
		if (s.B()) {
			menu.Show(pt, owner);
			LI(menu.GetID() != nullptr); LI(::IsMenu(hmenu));
		}
	}
	menu.Destroy();
	LI(menu.GetID() != nullptr);
}

}

extern "C" {

// Finds the system's functions and registers the window class.
void notex_platwin_oracle_start(void *instance) {
	Platform_Initialise(instance);
}

void notex_platwin_oracle_finish() {
	Platform_Finalise(false);
}

// Runs one script and returns its log, which the next run replaces.
const double *notex_platwin_oracle_run(int kind, const int64_t *ints, size_t nInts, const double *reals, size_t nReals, const char *text, size_t nText, size_t *length) {
	logValues.clear();
	screen = {};
	d2d = {};
	Script s { ints, nInts, reals, nReals, text, nText };
	switch (kind) {
	case 1: { ListRun run(s); run.Run(); break; }
	case 2: RunWindow(s); break;
	case 3: RunDpi(s); break;
	case 4: RunCursor(s); break;
	case 5: RunBitMap(s); break;
	case 6: RunHelpers(s); break;
	case 7: RunPlatform(); break;
	case 8: RunMenu(s); break;
	default: break;
	}
	*length = logValues.size();
	return logValues.data();
}

int notex_platwin_oracle_desktop_redraws() {
	return std::exchange(desktopRedraws, 0);
}

}
