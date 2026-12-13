// Oracle for the Rust port of Scintilla's editor window (src/sci/win32/scintilla_win). The
// original ScintillaWin.cxx is included here unchanged and the rest of Scintilla is compiled
// beside it; the build renames their namespace. It runs as a real window, and the user's
// session is replaced by functions of tests/sci_scintilla_win_oracle_reference.rs
// (native_sci_scintilla_win_system.h), which the port calls as well. Everything that
// happens goes through notex_win_log into one log, whose lines must be the same for both.
//
// This file adds what the original takes from other files that are not part of the
// comparison: surfaces and fonts, which record their calls, unless a test wants those of
// the original SurfaceGDI.cxx for GDI or of SurfaceD2D.cxx for Direct2D, the objects of Direct2D and DXGI, OLE drag and drop, and the Hanja dictionary. A COM object is a table of methods
// made here, of which only those that the original uses do something; its place in the
// table is found by calling it on an object whose methods are numbered.
//
// Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include "scintilla/win32/ScintillaWin.cxx"

#include "scintilla/src/RESearch.h"
#include "scintilla/win32/SurfaceGDI.h"

bool notexWinPrepared = false;

std::string g_exceptionMessage;

extern "C" {

double notex_win_clock() noexcept;
double notex_win_font_metric(int metric, double size) noexcept;
double notex_win_measure(int utf8, double size, const char *text, size_t length, double *positions) noexcept;
int notex_win_replace_hanja(wchar_t *text, size_t length) noexcept;
int notex_win_real_surfaces() noexcept;
HRESULT notex_win_dropped_query(const FORMATETC *format) noexcept;
HRESULT notex_win_dropped_get(const FORMATETC *format, STGMEDIUM *medium) noexcept;
HRESULT notex_win_drag_loop(DWORD allowed, DWORD *effect) noexcept;

}

double NotexOracleClock() noexcept { return notex_win_clock(); }

// Declared in Document.cxx too, see native_sci_view_oracle.cxx.
class BuiltinRegex : public RegexSearchBase {
public:
	explicit BuiltinRegex(CharClassify *charClassTable) : search(charClassTable) {}

	Sci::Position FindText(Document *doc, Sci::Position minPos, Sci::Position maxPos, const char *s,
                        bool caseSensitive, bool word, bool wordStart, FindOption flags,
                        Sci::Position *length) override;

	const char *SubstituteByPosition(Document *doc, const char *text, Sci::Position *length) override;

private:
	RESearch search;
	std::string substituted;
};

RegexSearchBase *Scintilla::Internal::CreateRegexSearch(CharClassify *charClassTable) {
	return new BuiltinRegex(charClassTable);
}

namespace {

template <typename T>
double N(T value) noexcept { return static_cast<double>(value); }

void Log(const char *name, std::initializer_list<double> values = {}, std::string_view text = {}) noexcept {
	notex_win_log(name, values.begin(), values.size(), text.data(), text.size());
}

int64_t Ask(const char *name, std::initializer_list<double> values = {}) noexcept {
	return notex_win_ask(name, values.begin(), values.size(), nullptr, 0);
}

// The script's result as that of a COM method.
HRESULT AskResult(const char *name, std::initializer_list<double> values = {}) noexcept {
	switch (Ask(name, values)) {
	case 0: return S_OK;
	case 2: return D2DERR_RECREATE_TARGET;
	default: return E_FAIL;
	}
}

// Fonts and surfaces

struct OracleFont : public FontWin {
	double size;
	CharacterSet characterSet;
	OracleFont(double size_, CharacterSet characterSet_) noexcept : size(size_), characterSet(characterSet_) {}
	HFONT HFont() const noexcept override {
		LOGFONTW lf {};
		lf.lfHeight = -static_cast<LONG>(size);
		return ::CreateFontIndirectW(&lf);
	}
	std::unique_ptr<FontWin> Duplicate() const override { return std::make_unique<OracleFont>(size, characterSet); }
	CharacterSet GetCharacterSet() const noexcept override { return characterSet; }
};

double SizeOf(const Font *font) noexcept { return font ? static_cast<const OracleFont *>(font)->size : 0; }
double ColourOf(ColourRGBA colour) noexcept { return N(static_cast<uint32_t>(colour.AsInteger())); }

/// Every byte is as wide, from left to right, whatever the direction of the text.
class OracleLayout final : public IScreenLineLayout {
	size_t length;
public:
	explicit OracleLayout(size_t length_) noexcept : length(length_) {}
	size_t PositionFromX(XYPOSITION xDistance, bool) override { return std::min(static_cast<size_t>(std::max(xDistance, 0.0) / 8.0), length); }
	XYPOSITION XFromPosition(size_t caretPosition) override { return static_cast<XYPOSITION>(caretPosition) * 8.0; }
	std::vector<Interval> FindRangeIntervals(size_t start, size_t end) override { return { { XFromPosition(start), XFromPosition(end) } }; }
};

class OracleSurface : public Surface, public ISetRenderingParams {
	const Technology technology;
	bool unicode = false;
	static double Metric(int metric, const Font *font) noexcept { return notex_win_font_metric(metric, SizeOf(font)); }
	static double Measure(bool utf8, const Font *font, std::string_view text, XYPOSITION *positions) noexcept {
		return notex_win_measure(utf8, SizeOf(font), text.data(), text.size(), positions);
	}
	static void Shape(const char *name, PRectangle rc, std::initializer_list<double> more) {
		std::vector<double> values { rc.left, rc.top, rc.right, rc.bottom };
		values.insert(values.end(), more);
		notex_win_log(name, values.data(), values.size(), nullptr, 0);
	}
	static void Points(const char *name, const Point *pts, size_t npts, std::initializer_list<double> more) {
		std::vector<double> values(more);
		for (size_t i = 0; i < npts; i++) {
			values.push_back(pts[i].x);
			values.push_back(pts[i].y);
		}
		notex_win_log(name, values.data(), values.size(), nullptr, 0);
	}
	static void Text(const char *name, PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore, double back) noexcept {
		Log(name, { rc.left, rc.top, rc.right, rc.bottom, SizeOf(font), ybase, ColourOf(fore), back }, text);
	}
public:
	explicit OracleSurface(Technology technology_) noexcept : technology(technology_) {}
	void SetRenderingParams(std::shared_ptr<RenderingParams> params) override;

	void Init(WindowID wid) override { Log("Init", { N(wid != nullptr) }); }
	void Init(SurfaceID sid, WindowID wid) override { Log("InitDrawing", { N(sid != nullptr), N(wid != nullptr) }); }
	std::unique_ptr<Surface> AllocatePixMap(int width, int height) override {
		Log("AllocatePixMap", { N(width), N(height) });
		return std::make_unique<OracleSurface>(technology);
	}
	void SetMode(SurfaceMode mode) override {
		unicode = mode.codePage == CpUtf8;
		Log("SetMode", { N(mode.codePage), N(mode.bidiR2L) });
	}
	void Release() noexcept override { Log("Release"); }
	// Lines are laid out on one thread.
	int SupportsFeature(Supports feature) noexcept override { return feature != Supports::ThreadSafeMeasureWidths; }
	bool Initialised() override { return true; }
	int LogPixelsY() override { return 96; }
	int PixelDivisions() override { return 1; }
	int DeviceHeightFont(int points) override { return points; }
	void LineDraw(Point start, Point end, Stroke stroke) override { Log("LineDraw", { start.x, start.y, end.x, end.y, ColourOf(stroke.colour), stroke.width }); }
	void PolyLine(const Point *pts, size_t npts, Stroke stroke) override { Points("PolyLine", pts, npts, { ColourOf(stroke.colour), stroke.width }); }
	void Polygon(const Point *pts, size_t npts, FillStroke fs) override { Points("Polygon", pts, npts, { ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour) }); }
	void RectangleDraw(PRectangle rc, FillStroke fs) override { Shape("RectangleDraw", rc, { ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour) }); }
	void RectangleFrame(PRectangle rc, Stroke stroke) override { Shape("RectangleFrame", rc, { ColourOf(stroke.colour), stroke.width }); }
	void FillRectangle(PRectangle rc, Scintilla::Internal::Fill fill) override { Shape("FillRectangle", rc, { ColourOf(fill.colour) }); }
	void FillRectangleAligned(PRectangle rc, Scintilla::Internal::Fill fill) override { Shape("FillRectangleAligned", rc, { ColourOf(fill.colour) }); }
	void FillRectangle(PRectangle rc, Surface &) override { Shape("FillPattern", rc, {}); }
	void RoundedRectangle(PRectangle rc, FillStroke fs) override { Shape("RoundedRectangle", rc, { ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour) }); }
	void AlphaRectangle(PRectangle rc, XYPOSITION cornerSize, FillStroke fs) override { Shape("AlphaRectangle", rc, { cornerSize, ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour) }); }
	void GradientRectangle(PRectangle rc, const std::vector<ColourStop> &stops, GradientOptions options) override { Shape("GradientRectangle", rc, { N(stops.size()), N(options) }); }
	void DrawRGBAImage(PRectangle rc, int width, int height, const unsigned char *) override { Shape("DrawRGBAImage", rc, { N(width), N(height) }); }
	void Ellipse(PRectangle rc, FillStroke fs) override { Shape("Ellipse", rc, { ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour) }); }
	void Stadium(PRectangle rc, FillStroke fs, Ends ends) override { Shape("Stadium", rc, { ColourOf(fs.fill.colour), ColourOf(fs.stroke.colour), N(ends) }); }
	void Copy(PRectangle rc, Point from, Surface &) override { Shape("Copy", rc, { from.x, from.y }); }
	std::unique_ptr<IScreenLineLayout> Layout(const IScreenLine *) override;

	void DrawTextNoClip(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override {
		Text("DrawTextNoClip", rc, font, ybase, text, fore, ColourOf(back));
	}
	void DrawTextClipped(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override {
		Text("DrawTextClipped", rc, font, ybase, text, fore, ColourOf(back));
	}
	void DrawTextTransparent(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore) override {
		Text("DrawTextTransparent", rc, font, ybase, text, fore, -1);
	}
	void MeasureWidths(const Font *font, std::string_view text, XYPOSITION *positions) override { Measure(unicode, font, text, positions); }
	XYPOSITION WidthText(const Font *font, std::string_view text) override { return Measure(unicode, font, text, nullptr); }
	void DrawTextNoClipUTF8(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override {
		Text("DrawTextNoClipUTF8", rc, font, ybase, text, fore, ColourOf(back));
	}
	void DrawTextClippedUTF8(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override {
		Text("DrawTextClippedUTF8", rc, font, ybase, text, fore, ColourOf(back));
	}
	void DrawTextTransparentUTF8(PRectangle rc, const Font *font, XYPOSITION ybase, std::string_view text, ColourRGBA fore) override {
		Text("DrawTextTransparentUTF8", rc, font, ybase, text, fore, -1);
	}
	void MeasureWidthsUTF8(const Font *font, std::string_view text, XYPOSITION *positions) override { Measure(true, font, text, positions); }
	XYPOSITION WidthTextUTF8(const Font *font, std::string_view text) override { return Measure(true, font, text, nullptr); }

	XYPOSITION Ascent(const Font *font) override { return Metric(0, font); }
	XYPOSITION Descent(const Font *font) override { return Metric(1, font); }
	XYPOSITION InternalLeading(const Font *font) override { return Metric(2, font); }
	XYPOSITION Height(const Font *font) override { return Metric(3, font); }
	XYPOSITION AverageCharWidth(const Font *font) override { return Metric(4, font); }

	void SetClip(PRectangle rc) override { Shape("SetClip", rc, {}); }
	void PopClip() override { Log("PopClip"); }
	void FlushCachedState() override { Log("FlushCachedState"); }
	void FlushDrawing() override { Log("FlushDrawing"); }
};

std::unique_ptr<IScreenLineLayout> OracleSurface::Layout(const IScreenLine *screenLine) {
	Log("Layout", { screenLine->Width(), static_cast<double>(screenLine->RepresentationCount()) }, screenLine->Text());
	return std::make_unique<OracleLayout>(screenLine->Length());
}

// COM objects

enum class Kind { other, device3D, target };

struct Object {
	void *const *methods;
	LONG references;
	Kind kind;
	double gamma;
};

int liveTargets = 0;

constexpr size_t methodCount = 256;
size_t numberCalled = 0;

template <size_t number>
HRESULT STDMETHODCALLTYPE Numbered(void *) noexcept {
	numberCalled = number;
	return S_OK;
}

template <size_t... numbers>
std::array<void *, sizeof...(numbers)> NumberedMethods(std::index_sequence<numbers...>) noexcept {
	return { reinterpret_cast<void *>(Numbered<numbers>)... };
}

void STDMETHODCALLTYPE Unexpected(void *) noexcept {
	fprintf(stderr, "a COM method that the original is not known to use\n");
	abort();
}

// The methods of one interface.
class Methods {
	std::array<void *, methodCount> methods;
public:
	Methods() noexcept;
	// `call` calls the method on an object with numbered ones.
	template <typename Interface, typename Call, typename Function>
	Methods &Set(Call call, Function function) {
		static std::array<void *, methodCount> numbered = NumberedMethods(std::make_index_sequence<methodCount>());
		void *const *table = numbered.data();
		// Volatile, so that the compiler does not look for the method itself.
		void *volatile object = &table;
		call(static_cast<Interface *>(object));
		methods[numberCalled] = reinterpret_cast<void *>(function);
		return *this;
	}
	void *const *Table() const noexcept { return methods.data(); }
};

template <typename Interface>
Interface *Make(Kind kind = Kind::other, double gamma = 0);

HRESULT STDMETHODCALLTYPE ObjectQueryInterface(Object *object, REFIID, void **result) noexcept {
	if (object->kind == Kind::device3D) {
		*result = Make<IDXGIDevice>();
		return S_OK;
	}
	object->references++;
	*result = object;
	return S_OK;
}

ULONG STDMETHODCALLTYPE ObjectAddRef(Object *object) noexcept { return ++object->references; }

ULONG STDMETHODCALLTYPE ObjectRelease(Object *object) noexcept {
	const ULONG references = --object->references;
	if (references == 0) {
		if (object->kind == Kind::target)
			liveTargets--;
		delete object;
	}
	return references;
}

Methods::Methods() noexcept {
	methods.fill(reinterpret_cast<void *>(Unexpected));
	methods[0] = reinterpret_cast<void *>(ObjectQueryInterface);
	methods[1] = reinterpret_cast<void *>(ObjectAddRef);
	methods[2] = reinterpret_cast<void *>(ObjectRelease);
}

// The end of a method that makes an object.
template <typename Interface, typename Result>
HRESULT Made(HRESULT hr, Result **result, Kind kind = Kind::other, double gamma = 0) {
	if (SUCCEEDED(hr))
		*result = Make<Interface>(kind, gamma);
	return hr;
}

HRESULT STDMETHODCALLTYPE CreateHwndTarget(Object *, const D2D1_RENDER_TARGET_PROPERTIES *rt, const D2D1_HWND_RENDER_TARGET_PROPERTIES *hwnd, ID2D1HwndRenderTarget **result) {
	return Made<ID2D1HwndRenderTarget>(AskResult("CreateHwndRenderTarget", {
		N(hwnd->pixelSize.width), N(hwnd->pixelSize.height), rt->dpiX, N(hwnd->presentOptions == D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS)
	}), result, Kind::target);
}
HRESULT STDMETHODCALLTYPE CreateDevice2D(Object *, IDXGIDevice *, ID2D1Device **result) { return Made<ID2D1Device>(AskResult("CreateDevice"), result); }
HRESULT STDMETHODCALLTYPE CreateContext(Object *, D2D1_DEVICE_CONTEXT_OPTIONS, ID2D1DeviceContext **result) {
	return Made<ID2D1DeviceContext>(AskResult("CreateDeviceContext"), result, Kind::target);
}
HRESULT STDMETHODCALLTYPE GetAdapter(Object *, IDXGIAdapter **result) { return Made<IDXGIAdapter>(AskResult("GetAdapter"), result); }
HRESULT STDMETHODCALLTYPE GetParentFactory(Object *, REFIID, void **result) { return Made<IDXGIFactory2>(AskResult("GetParent"), result); }
HRESULT STDMETHODCALLTYPE MakeSwapChain(Object *, IUnknown *, HWND, const DXGI_SWAP_CHAIN_DESC1 *desc, const DXGI_SWAP_CHAIN_FULLSCREEN_DESC *, IDXGIOutput *, IDXGISwapChain1 **result) {
	return Made<IDXGISwapChain1>(AskResult("CreateSwapChainForHwnd", { N(desc->Format), N(desc->BufferCount) }), result);
}
HRESULT STDMETHODCALLTYPE GetBuffer(Object *, UINT, REFIID, void **result) { return Made<IDXGISurface>(AskResult("GetBuffer"), result); }
HRESULT STDMETHODCALLTYPE ResizeBuffers(Object *, UINT, UINT, UINT, DXGI_FORMAT, UINT) { return AskResult("ResizeBuffers"); }
HRESULT STDMETHODCALLTYPE Present(Object *, UINT interval, UINT, const DXGI_PRESENT_PARAMETERS *) { return AskResult("Present1", { N(interval) }); }
HRESULT STDMETHODCALLTYPE MakeBitmap(Object *, IDXGISurface *, const D2D1_BITMAP_PROPERTIES1 *properties, ID2D1Bitmap1 **result) {
	return Made<ID2D1Bitmap1>(AskResult("CreateBitmapFromDxgiSurface", { properties->dpiX, properties->dpiY }), result);
}
void STDMETHODCALLTYPE SetTarget(Object *, ID2D1Image *image) { Log("SetTarget", { N(image != nullptr) }); }
void STDMETHODCALLTYPE BeginDraw(Object *) { Log("BeginDraw"); }
HRESULT STDMETHODCALLTYPE EndDraw(Object *, D2D1_TAG *, D2D1_TAG *) { return AskResult("EndDraw"); }
HRESULT STDMETHODCALLTYPE Resize(Object *, const D2D1_SIZE_U *size) { return AskResult("Resize", { N(size->width), N(size->height) }); }
HRESULT STDMETHODCALLTYPE BindDC(Object *, HDC hdc, const RECT *rc) { return AskResult("BindDC", { N(hdc != nullptr), N(rc->left), N(rc->top), N(rc->right), N(rc->bottom) }); }
HRESULT STDMETHODCALLTYPE MonitorParams(Object *, HMONITOR monitor, IDWriteRenderingParams **result) {
	return Made<IDWriteRenderingParams>(AskResult("CreateMonitorRenderingParams", { N(monitor != nullptr) }), result);
}
HRESULT STDMETHODCALLTYPE CustomParams(Object *, FLOAT gamma, FLOAT, FLOAT, FLOAT, DWRITE_PIXEL_GEOMETRY, DWRITE_RENDERING_MODE, IDWriteRenderingParams1 **result) {
	return Made<IDWriteRenderingParams1>(AskResult("CreateCustomRenderingParams", { gamma }), result, Kind::other, gamma);
}
FLOAT STDMETHODCALLTYPE ParamsFloat(Object *) { return 0.5f; }
DWRITE_PIXEL_GEOMETRY STDMETHODCALLTYPE ParamsGeometry(Object *) { return DWRITE_PIXEL_GEOMETRY_RGB; }
DWRITE_RENDERING_MODE STDMETHODCALLTYPE ParamsMode(Object *) { return DWRITE_RENDERING_MODE_DEFAULT; }

const Methods *MethodsOf(ID2D1Factory1 *) {
	static const Methods methods = Methods()
		.Set<ID2D1Factory1>([](auto *p) {
			p->CreateHwndRenderTarget(static_cast<const D2D1_RENDER_TARGET_PROPERTIES *>(nullptr), static_cast<const D2D1_HWND_RENDER_TARGET_PROPERTIES *>(nullptr), nullptr);
		}, CreateHwndTarget)
		.Set<ID2D1Factory1>([](auto *p) { p->CreateDevice(nullptr, static_cast<ID2D1Device **>(nullptr)); }, CreateDevice2D);
	return &methods;
}
const Methods *MethodsOf(ID2D1Device *) {
	static const Methods methods = Methods()
		.Set<ID2D1Device>([](auto *p) { p->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, static_cast<ID2D1DeviceContext **>(nullptr)); }, CreateContext);
	return &methods;
}
template <typename Interface>
Methods DrawingMethods() {
	Methods methods;
	methods.Set<Interface>([](auto *p) { p->BeginDraw(); }, BeginDraw);
	methods.Set<Interface>([](auto *p) { p->EndDraw(nullptr, nullptr); }, EndDraw);
	return methods;
}
const Methods *MethodsOf(ID2D1HwndRenderTarget *) {
	static const Methods methods = DrawingMethods<ID2D1HwndRenderTarget>()
		.Set<ID2D1HwndRenderTarget>([](auto *p) { p->Resize(static_cast<const D2D1_SIZE_U *>(nullptr)); }, Resize);
	return &methods;
}
const Methods *MethodsOf(ID2D1DCRenderTarget *) {
	static const Methods methods = DrawingMethods<ID2D1DCRenderTarget>()
		.Set<ID2D1DCRenderTarget>([](auto *p) { p->BindDC(nullptr, nullptr); }, BindDC);
	return &methods;
}
const Methods *MethodsOf(ID2D1DeviceContext *) {
	static const Methods methods = DrawingMethods<ID2D1DeviceContext>()
		.Set<ID2D1DeviceContext>([](auto *p) { p->SetTarget(nullptr); }, SetTarget)
		.Set<ID2D1DeviceContext>([](auto *p) {
			p->CreateBitmapFromDxgiSurface(nullptr, static_cast<const D2D1_BITMAP_PROPERTIES1 *>(nullptr), static_cast<ID2D1Bitmap1 **>(nullptr));
		}, MakeBitmap);
	return &methods;
}
const Methods *MethodsOf(IDXGIDevice *) {
	static const Methods methods = Methods().Set<IDXGIDevice>([](auto *p) { p->GetAdapter(nullptr); }, GetAdapter);
	return &methods;
}
const Methods *MethodsOf(IDXGIAdapter *) {
	static const Methods methods = Methods().Set<IDXGIAdapter>([](auto *p) { p->GetParent(IID_IUnknown, nullptr); }, GetParentFactory);
	return &methods;
}
const Methods *MethodsOf(IDXGIFactory2 *) {
	static const Methods methods = Methods()
		.Set<IDXGIFactory2>([](auto *p) { p->CreateSwapChainForHwnd(nullptr, nullptr, nullptr, nullptr, nullptr, nullptr); }, MakeSwapChain);
	return &methods;
}
const Methods *MethodsOf(IDXGISwapChain1 *) {
	static const Methods methods = Methods()
		.Set<IDXGISwapChain1>([](auto *p) { p->GetBuffer(0, IID_IUnknown, nullptr); }, GetBuffer)
		.Set<IDXGISwapChain1>([](auto *p) { p->ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, 0); }, ResizeBuffers)
		.Set<IDXGISwapChain1>([](auto *p) { p->Present1(0, 0, nullptr); }, Present);
	return &methods;
}
const Methods *MethodsOf(IDWriteFactory1 *) {
	static const Methods methods = Methods()
		.Set<IDWriteFactory1>([](auto *p) { p->CreateMonitorRenderingParams(nullptr, nullptr); }, MonitorParams)
		.Set<IDWriteFactory1>([](auto *p) {
			p->CreateCustomRenderingParams(0.0f, 0.0f, 0.0f, 0.0f, DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_DEFAULT, static_cast<IDWriteRenderingParams1 **>(nullptr));
		}, CustomParams);
	return &methods;
}
// Also of IDWriteRenderingParams1, which every object of these is.
const Methods *MethodsOf(IDWriteRenderingParams *) {
	using Params = IDWriteRenderingParams1;
	static const Methods methods = Methods()
		.Set<Params>([](auto *p) { p->GetEnhancedContrast(); }, ParamsFloat)
		.Set<Params>([](auto *p) { p->GetGrayscaleEnhancedContrast(); }, ParamsFloat)
		.Set<Params>([](auto *p) { p->GetClearTypeLevel(); }, ParamsFloat)
		.Set<Params>([](auto *p) { p->GetPixelGeometry(); }, ParamsGeometry)
		.Set<Params>([](auto *p) { p->GetRenderingMode(); }, ParamsMode);
	return &methods;
}
// Objects that are only passed on.
const Methods *MethodsOf(IUnknown *) {
	static const Methods methods;
	return &methods;
}

template <typename Interface>
Interface *Make(Kind kind, double gamma) {
	if (kind == Kind::target)
		liveTargets++;
	return reinterpret_cast<Interface *>(new Object { MethodsOf(static_cast<Interface *>(nullptr))->Table(), 1, kind, gamma });
}

void OracleSurface::SetRenderingParams(std::shared_ptr<RenderingParams> params) {
	const Object *custom = params ? reinterpret_cast<const Object *>(params->customRenderingParams.Get()) : nullptr;
	Log("SetRenderingParams", { N(params && params->defaultRenderingParams), custom ? custom->gamma : 0 });
}

// Text from another program.
class DroppedData final : public IDataObject {
public:
	STDMETHODIMP QueryInterface(REFIID, PVOID *) override { return E_NOINTERFACE; }
	STDMETHODIMP_(ULONG) AddRef() override { return 1; }
	STDMETHODIMP_(ULONG) Release() override { return 1; }
	STDMETHODIMP GetData(FORMATETC *format, STGMEDIUM *medium) override { return notex_win_dropped_get(format, medium); }
	STDMETHODIMP GetDataHere(FORMATETC *, STGMEDIUM *) override { return E_NOTIMPL; }
	STDMETHODIMP QueryGetData(FORMATETC *format) override { return notex_win_dropped_query(format); }
	STDMETHODIMP GetCanonicalFormatEtc(FORMATETC *, FORMATETC *) override { return E_NOTIMPL; }
	STDMETHODIMP SetData(FORMATETC *, STGMEDIUM *, BOOL) override { return E_NOTIMPL; }
	STDMETHODIMP EnumFormatEtc(DWORD, IEnumFORMATETC **) override { return E_NOTIMPL; }
	STDMETHODIMP DAdvise(FORMATETC *, DWORD, IAdviseSink *, PDWORD) override { return E_NOTIMPL; }
	STDMETHODIMP DUnadvise(DWORD) override { return E_NOTIMPL; }
	STDMETHODIMP EnumDAdvise(IEnumSTATDATA **) override { return E_NOTIMPL; }
};

std::map<HWND, IDropTarget *> dropTargets;
IDataObject *draggedData = nullptr;
IDropSource *dragSource = nullptr;

// The case folder of a window is private to it. Naming a member to instantiate a template
// is allowed all the same.
struct CaseFolderTag {
	friend auto CaseFolderOf(CaseFolderTag);
};
template <auto member>
struct CaseFolderAccess {
	friend auto CaseFolderOf(CaseFolderTag) { return member; }
};
template struct CaseFolderAccess<&ScintillaWin::CaseFolderForEncoding>;

}

namespace Scintilla::Internal {

// The original SurfaceD2D.cxx, whose names the build has changed. The first two choose
// between the original surfaces of GDI and Direct2D (native_sci_surface_d2d_oracle.cxx).
std::shared_ptr<Font> NotexD2dFont(const FontParameters &fp);
std::unique_ptr<Surface> NotexD2dSurface(Technology technology);
extern ID2D1Factory1 *notexD2dFactory;
extern IDWriteFactory1 *notexD2dWriteFactory;
bool NotexD2dLoad() noexcept;
HRESULT NotexD2dCreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES *properties, DCRenderTarget &dcRT) noexcept;
HRESULT NotexD2dCreateD3D(D3D11Device &device) noexcept;
BrushSolid NotexD2dBrushSolidCreate(ID2D1RenderTarget *pTarget, COLORREF colour) noexcept;
Geometry NotexD2dGeometryCreate() noexcept;
GeometrySink NotexD2dGeometrySinkCreate(ID2D1PathGeometry *geometry) noexcept;

std::shared_ptr<Font> Font::Allocate(const FontParameters &fp) {
	Log("Font", { fp.size, N(fp.weight), N(fp.italic), N(fp.characterSet), N(fp.technology) }, fp.faceName);
	if (notex_win_real_surfaces())
		return NotexD2dFont(fp);
	return std::make_shared<OracleFont>(fp.size, fp.characterSet);
}

std::unique_ptr<Surface> Surface::Allocate(Technology technology) {
	Log("Allocate", { N(technology) });
	if (notex_win_real_surfaces())
		return NotexD2dSurface(technology);
	return std::make_unique<OracleSurface>(technology);
}

ID2D1Factory1 *pD2DFactory = nullptr;
IDWriteFactory1 *pIDWriteFactory = nullptr;

bool LoadD2D() noexcept {
	if (notex_win_real_surfaces()) {
		const bool loaded = NotexD2dLoad();
		pD2DFactory = notexD2dFactory;
		pIDWriteFactory = notexD2dWriteFactory;
		return loaded;
	}
	static ID2D1Factory1 *const d2dFactory = Make<ID2D1Factory1>();
	static IDWriteFactory1 *const dWriteFactory = Make<IDWriteFactory1>();
	pD2DFactory = d2dFactory;
	pIDWriteFactory = dWriteFactory;
	return Ask("LoadD2D") == 0;
}
void ReleaseD2D() noexcept {}
HRESULT CreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES *properties, DCRenderTarget &dcRT) noexcept {
	if (notex_win_real_surfaces())
		return NotexD2dCreateDCRenderTarget(properties, dcRT);
	const HRESULT hr = AskResult("CreateDCRenderTarget", { N(properties->pixelFormat.format), N(properties->pixelFormat.alphaMode), properties->dpiX });
	if (SUCCEEDED(hr))
		dcRT.Attach(Make<ID2D1DCRenderTarget>(Kind::target));
	return hr;
}
HRESULT CreateD3D(D3D11Device &device) noexcept {
	if (notex_win_real_surfaces())
		return NotexD2dCreateD3D(device);
	const HRESULT hr = AskResult("CreateD3D");
	if (SUCCEEDED(hr))
		device.Attach(reinterpret_cast<ID3D11Device1 *>(Make<IUnknown>(Kind::device3D)));
	return hr;
}
// Only the cursor needs these, which is drawn without Direct2D unless the original one is
// wanted.
BrushSolid BrushSolidCreate(ID2D1RenderTarget *pTarget, COLORREF colour) noexcept { return NotexD2dBrushSolidCreate(pTarget, colour); }
Geometry GeometryCreate() noexcept { return NotexD2dGeometryCreate(); }
GeometrySink GeometrySinkCreate(ID2D1PathGeometry *geometry) noexcept { return NotexD2dGeometrySinkCreate(geometry); }

bool HanjaDict::GetHangulOfHanja(std::wstring &inout) noexcept {
	return notex_win_replace_hanja(inout.data(), inout.size()) != 0;
}

}

extern "C" {

#undef GetProcAddress
FARPROC WINAPI notex_win_get_proc_address(HMODULE module, LPCSTR name) {
	if (strcmp(name, "SetCoalescableTimer") == 0)
		return reinterpret_cast<FARPROC>(notex_win_set_coalescable_timer);
	return ::GetProcAddress(module, name);
}

HRESULT WINAPI notex_win_ole_initialize(LPVOID) { return AskResult("OleInitialize"); }
void WINAPI notex_win_ole_uninitialize() { Log("OleUninitialize"); }

HRESULT WINAPI notex_win_register_drag_drop(HWND hwnd, LPDROPTARGET target) {
	Log("RegisterDragDrop");
	dropTargets[hwnd] = target;
	return S_OK;
}

HRESULT WINAPI notex_win_revoke_drag_drop(HWND hwnd) {
	Log("RevokeDragDrop");
	dropTargets.erase(hwnd);
	return S_OK;
}

HRESULT WINAPI notex_win_do_drag_drop(LPDATAOBJECT data, LPDROPSOURCE source, DWORD allowed, LPDWORD effect) {
	draggedData = data;
	dragSource = source;
	const HRESULT hr = notex_win_drag_loop(allowed, effect);
	draggedData = nullptr;
	dragSource = nullptr;
	return hr;
}

// What OLE does with the drop target of a window, and with the source and the data while
// something is dragged. `data`: 0 none, 1 from another program, 2 what is dragged.
HRESULT notex_win_oracle_drag_call(HWND hwnd, int call, int data, DWORD keys, LONG x, LONG y, DWORD *effect) {
	static DroppedData dropped;
	IDataObject *object = data == 1 ? &dropped : data == 2 ? draggedData : nullptr;
	const POINTL pt { x, y };
	IDropTarget *target = dropTargets.at(hwnd);
	switch (call) {
	case 0: return dragSource->QueryContinueDrag(x, keys);
	case 1: return dragSource->GiveFeedback(keys);
	case 2: return target->DragEnter(object, keys, pt, effect);
	case 3: return target->DragOver(keys, pt, effect);
	case 4: return target->DragLeave();
	case 5: return target->Drop(object, keys, pt, effect);
	default: return E_INVALIDARG;
	}
}

HRESULT notex_win_oracle_query_dragged(FORMATETC *format) { return draggedData->QueryGetData(format); }
HRESULT notex_win_oracle_get_dragged(FORMATETC *format, STGMEDIUM *medium) { return draggedData->GetData(format, medium); }
HRESULT notex_win_oracle_canonical_format(FORMATETC *format) { return draggedData->GetCanonicalFormatEtc(nullptr, format); }

// The formats of the dragged data: as many as each of `counts` says, 0 starts again and a
// negative number skips. A copy goes on after each.
HRESULT notex_win_oracle_formats(DWORD direction, const int *counts, size_t length) {
	IEnumFORMATETC *formats = nullptr;
	const HRESULT hr = draggedData->EnumFormatEtc(direction, &formats);
	if (FAILED(hr))
		return hr;
	for (size_t i = 0; i < length; i++) {
		if (counts[i] < 0) {
			formats->Skip(-counts[i]);
		} else if (counts[i] == 0) {
			formats->Reset();
		} else {
			std::vector<FORMATETC> results(counts[i]);
			ULONG fetched = 99;
			const HRESULT hrNext = formats->Next(counts[i], results.data(), &fetched);
			Log("Next", { N(hrNext), N(fetched) });
			for (size_t n = 0; n < fetched; n++)
				Log("Format", { N(results[n].cfFormat), N(results[n].dwAspect), N(results[n].lindex), N(results[n].tymed) });
		}
		IEnumFORMATETC *copy = nullptr;
		formats->Clone(&copy);
		formats->Release();
		formats = copy;
	}
	formats->Release();
	return hr;
}

int notex_win_oracle_live_targets() { return liveTargets; }

void notex_win_oracle_prepare_again() { notexWinPrepared = false; }

void notex_win_oracle_set_exception_message(const char *text, size_t length) { g_exceptionMessage.assign(text, length); }

void notex_win_oracle_fold(HWND hwnd, const char *text, size_t length, char *folded) {
	ScintillaWin *sci = static_cast<ScintillaWin *>(PointerFromWindow(hwnd));
	const std::unique_ptr<CaseFolder> folder = (sci->*CaseFolderOf(CaseFolderTag()))();
	folder->Fold(folded, length, text, length);
}

}
