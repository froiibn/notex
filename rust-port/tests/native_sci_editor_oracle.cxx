// Oracle for the Rust port of Scintilla's Editor (src/sci/editor) and ScintillaBase
// (src/sci/scintilla_base). Editor.cxx, KeyMap.cxx, ScintillaBase.cxx, AutoComplete.cxx and
// CallTip.cxx are compiled unchanged into the view oracle archive, over the originals that
// the edit view oracle already drives there. Two things around them differ: how MinGW
// builds start layout threads (native_sci_run_threads.h) and the clock
// (native_sci_fake_clock.h).
//
// This file is the platform layer: OracleEditor and OracleBase
// (native_sci_editor_platform.h) implement the pure virtual functions over Editor and over
// ScintillaBase, and there are windows, a list box, a menu and surfaces that log. Every
// function that reaches the platform or the application is passed to one function of
// tests/sci_editor_oracle_reference.rs, which plays the application for both sides: it
// logs the call, answers it and may send messages back. The Rust port has the same
// platform layer there. Keep the two in step.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include <cassert>

#include "native_sci_edit_view_oracle.cxx"

#include "ScintillaStructures.h"
#include "scintilla/src/Editor.h"
#include "scintilla/src/AutoComplete.h"
#include "scintilla/src/CallTip.h"
#include "scintilla/src/ScintillaBase.h"

namespace {

// Calls to the application, numbered as `Call` in sci_editor_oracle_reference.rs.
enum class Call {
	SetHorizontalScrollPos, ModifyScrollBars, Copy, Paste, ClaimSelection, NotifyChange, NotifyParent, CopyToClipboard,
	SetMouseCapture, HaveMouseCapture, DefWndProc, RedrawRect, Redraw, ScrollText, NotifyCaretMove, UpdateSystemCaret,
	SetVerticalScrollPos, ReconfigureScrollBars, SetScrollBars, NotifyFocus, SetCtrlID, NotifyDoubleClick, KeyDefault,
	DisplayCursor, StartDrag, TickerRunning, TickerStart, TickerCancel, SetIdle, QueueIdleWork, UpdateBaseElements, AbandonPaint,
	ValidCodePage, WindowInvalidateAll, WindowInvalidateRectangle, WindowSetCursor,
	WindowDestroy, WindowShow, WindowPosition, CreateCallTipWindow, MenuShow, Lexer,
};

using CallBack = int64_t (*)(int editor, int call, const int64_t *ints, size_t nInts, const char *text, size_t nText, const void *notification);
CallBack callBack;

int64_t ToHost(int editor, Call call, std::initializer_list<int64_t> ints = {}, std::string_view text = {}, const NotificationData *notification = nullptr) {
	return callBack(editor, static_cast<int>(call), ints.begin(), ints.size(), text.data(), text.size(), notification);
}

bool quietFonts = false;

// Leaves the questions about fonts out of the log when the fonts have several names: the
// original then asks them in an order that depends on the addresses of the names.
class OracleSurface : public EditViewSurface {
	template <typename Func>
	static auto Quietly(Func func) {
		const size_t before = logValues.size();
		const auto result = func();
		if (quietFonts)
			logValues.resize(before);
		return result;
	}
public:
	std::unique_ptr<Surface> AllocatePixMap(int width, int height) override {
		L(102); LI(width); LI(height);
		return std::make_unique<OracleSurface>();
	}
	int DeviceHeightFont(int points) override { return Quietly([&]() { return EditViewSurface::DeviceHeightFont(points); }); }
	XYPOSITION WidthText(const Font *font_, std::string_view text) override { return Quietly([&]() { return EditViewSurface::WidthText(font_, text); }); }
	XYPOSITION WidthTextUTF8(const Font *font_, std::string_view text) override { return Quietly([&]() { return EditViewSurface::WidthTextUTF8(font_, text); }); }
	void MeasureWidthsUTF8(const Font *font_, std::string_view text, XYPOSITION *positions) override {
		// Whether a font is monospaced is also asked in that order
		if (quietFonts && text.substr(0, 6) == "Ayfi !")
			MeasureQuietly(font_, text, positions);
		else
			EditViewSurface::MeasureWidthsUTF8(font_, text, positions);
	}
	XYPOSITION Ascent(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Ascent(font_); }); }
	XYPOSITION Descent(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Descent(font_); }); }
	XYPOSITION InternalLeading(const Font *font_) override { return Quietly([&]() { return EditViewSurface::InternalLeading(font_); }); }
	XYPOSITION Height(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Height(font_); }); }
	XYPOSITION AverageCharWidth(const Font *font_) override { return Quietly([&]() { return EditViewSurface::AverageCharWidth(font_); }); }
};

double clockNow;
double clockStep;
PRectangle clientRectangle;

template <typename T>
int64_t N(T value) { return static_cast<int64_t>(value); }

void LB(bool v) { LI(v); }
void LPoint(Point pt) { L(pt.x); L(pt.y); }
void LSP(SelectionPosition sp) { LI(sp.Position()); LI(sp.VirtualSpace()); }
void LRange(const SelectionRange &range) { LSP(range.caret); LSP(range.anchor); }

void LHash(std::string_view bytes) {
	LI(static_cast<int64_t>(bytes.size()));
	LI(Fnv(reinterpret_cast<const unsigned char *>(bytes.data()), bytes.size()));
}

// The windows of an editor, all with numbers of their own.
enum class WindowKind { Main, Margin, List, CallTip };

WindowID WindowOf(WindowKind kind, int editor) { return reinterpret_cast<WindowID>(static_cast<intptr_t>(static_cast<int>(kind) * 1000 + editor + 1)); }
int EditorOf(WindowID wid) { return static_cast<int>(reinterpret_cast<intptr_t>(wid) % 1000) - 1; }
int64_t KindOf(WindowID wid) { return reinterpret_cast<intptr_t>(wid) / 1000; }

PRectangle monitorRectangle;
Point visibleOrigin;

// The editor whose list box is made next.
int makingEditor;

// A list box in memory, which reads its list as the Win32 one does (ListBoxX::SetList),
// and tells of a selection before Select returns as that does. What can not reach an
// application is only logged.
class OracleListBox : public ListBox {
	int number = makingEditor;
	int lineHeight = 10;
	int visibleRows = 9;
	IListBoxDelegate *delegate = nullptr;
	void Notify(ListBoxEvent::EventType type) {
		if (delegate) {
			ListBoxEvent event(type);
			delegate->ListNotify(&event);
		}
	}
public:
	std::vector<std::string> items;
	int selection = -1;

	void SetFont(const Font *font) override { L(200); L(FontId(font)); }
	void Create(Window &parent, int ctrlID, Point location, int lineHeight_, bool unicodeMode, Technology technology) override {
		L(201); LI(reinterpret_cast<intptr_t>(parent.GetID())); LI(ctrlID); LPoint(location); LI(lineHeight_); LB(unicodeMode); LI(N(technology));
		lineHeight = lineHeight_;
		wid = WindowOf(WindowKind::List, number);
	}
	void SetAverageCharWidth(int width) override { L(202); LI(width); }
	void SetVisibleRows(int rows) override { L(203); LI(rows); visibleRows = rows; }
	int GetVisibleRows() const override { L(204); return visibleRows; }
	PRectangle GetDesiredRect() override {
		L(205);
		size_t longest = 0;
		for (const std::string &item : items)
			longest = std::max(longest, item.size());
		return PRectangle(0, 0, 10.5 + 7.0 * static_cast<double>(longest), 4.0 + static_cast<double>(std::min(N(items.size()), N(visibleRows)) * lineHeight));
	}
	int CaretFromEdge() override { L(206); return 7; }
	void Clear() noexcept override { L(207); items.clear(); selection = -1; }
	void Append(char *, int) override { L(-1); }
	int Length() override { L(208); return static_cast<int>(items.size()); }
	void Select(int n) override {
		L(209); LI(n);
		selection = n >= 0 && n < N(items.size()) ? n : -1;
		Notify(ListBoxEvent::EventType::selectionChange);
	}
	int GetSelection() override { L(210); return selection; }
	int Find(const char *) override { L(-1); return -1; }
	std::string GetValue(int n) override {
		L(211); LI(n);
		return static_cast<size_t>(n) < items.size() ? items[n] : std::string();
	}
	void RegisterImage(int type, const char *xpm_data) override { L(212); LI(type); const XPM xpm(xpm_data); LI(xpm.GetWidth()); LI(xpm.GetHeight()); }
	void RegisterRGBAImage(int type, int width, int height, const unsigned char *pixels) override {
		L(213); LI(type); LI(width); LI(height);
		const RGBAImage image(width, height, 1.0F, pixels);
		LHash(std::string_view(reinterpret_cast<const char *>(image.Pixels()), image.CountBytes()));
	}
	void ClearRegisteredImages() override { L(214); }
	void SetDelegate(IListBoxDelegate *lbDelegate) override { L(215); LB(lbDelegate != nullptr); delegate = lbDelegate; }
	void SetList(const char *list, char separator, char typesep) override {
		L(216); LText(list); LI(separator); LI(typesep);
		items.clear();
		selection = -1;
		const std::string_view words(list);
		size_t start = 0;
		size_t type = SIZE_MAX;
		for (size_t i = 0; i <= words.size(); i++) {
			if (i == words.size() || words[i] == separator) {
				items.emplace_back(words.substr(start, std::min(i, type) - start));
				start = i + 1;
				type = SIZE_MAX;
			} else if (words[i] == typesep) {
				type = i;
			}
		}
	}
	void SetOptions(ListOptions options) override {
		L(217);
		for (const ColourOptional &colour : { options.fore, options.back, options.foreSelected, options.backSelected }) {
			LB(colour.has_value());
			if (colour)
				LColour(*colour);
		}
		LI(N(options.options)); L(options.imageScale);
	}
	void DoubleClick() { Notify(ListBoxEvent::EventType::doubleClick); }
};

// What the tests do with an editor of either kind.
class OracleView {
public:
	virtual ~OracleView() = default;
	virtual sptr_t Send(Message iMessage, uptr_t wParam, sptr_t lParam) = 0;
	virtual int64_t Operate(int op, const int64_t *i, const double *r, std::string_view text) = 0;
	virtual void LogState() = 0;
	virtual void SetStatus(Status status) = 0;
};

// The encoding of the platform: every byte that is not ASCII is one character.
std::string ToUTF8(std::string_view encoded) {
	std::string result;
	for (const unsigned char ch : encoded) {
		if (ch < 0x80) {
			result.push_back(static_cast<char>(ch));
		} else {
			result.push_back(static_cast<char>(0xC0 | (ch >> 6)));
			result.push_back(static_cast<char>(0x80 | (ch & 0x3F)));
		}
	}
	return result;
}

std::string FromUTF8(std::string_view utf8) {
	std::string result;
	for (size_t i = 0; i < utf8.size(); i++) {
		const unsigned char ch = utf8[i];
		if ((ch & 0xFE) == 0xC2 && i + 1 < utf8.size()) {
			result.push_back(static_cast<char>((ch << 6) | (utf8[i + 1] & 0x3F)));
			i++;
		} else {
			result.push_back(static_cast<char>(ch));
		}
	}
	return result;
}

#define ORACLE_CLASS OracleEditor
#define ORACLE_BASE Editor
#include "native_sci_editor_platform.h"
#undef ORACLE_CLASS
#undef ORACLE_BASE

#define ORACLE_CLASS OracleBase
#define ORACLE_BASE ScintillaBase
#define ORACLE_POPUPS
#include "native_sci_editor_platform.h"

std::array<std::unique_ptr<OracleView>, 2> editors;

// As ScintillaWin::WndProc: no exception leaves it.
template <typename Func>
int64_t Guarded(OracleView &editor, Func func) {
	try {
		return func();
	} catch (std::bad_alloc &) {
		editor.SetStatus(Status::BadAlloc);
	} catch (const Failure &failure) {
		editor.SetStatus(failure.status);
	} catch (...) {
		editor.SetStatus(Status::Failure);
	}
	LI(-99);
	return 0;
}

}

double NotexOracleClock() noexcept {
	const double now = clockNow;
	clockNow += clockStep;
	return now;
}

namespace Scintilla::Internal {

std::unique_ptr<Surface> Surface::Allocate(Technology technology) {
	L(110); LI(N(technology));
	return std::make_unique<OracleSurface>();
}

Window::~Window() noexcept = default;

// A window that the application has made the editor destroy meanwhile. Windows ignores what
// is done with it.
static bool Gone(WindowID wid) {
	if (!wid)
		LI(-320);
	return !wid;
}

void Window::Destroy() noexcept {
	if (wid)
		ToHost(EditorOf(wid), Call::WindowDestroy, { KindOf(wid) });
	wid = nullptr;
}
PRectangle Window::GetPosition() const { return clientRectangle; }
void Window::SetPosition(PRectangle) {}
void Window::SetPositionRelative(PRectangle rc, const Window *relativeTo) {
	LRect(rc);
	if (Gone(wid))
		return;
	ToHost(EditorOf(wid), Call::WindowPosition, { KindOf(wid), KindOf(relativeTo->GetID()) });
}
PRectangle Window::GetClientPosition() const { return clientRectangle; }
void Window::Show(bool show) { if (!Gone(wid)) ToHost(EditorOf(wid), Call::WindowShow, { KindOf(wid), show }); }
void Window::InvalidateAll() { if (!Gone(wid)) ToHost(EditorOf(wid), Call::WindowInvalidateAll, { KindOf(wid) }); }
void Window::InvalidateRectangle(PRectangle rc) {
	if (Gone(wid))
		return;
	ToHost(EditorOf(wid), Call::WindowInvalidateRectangle, { N(rc.left), N(rc.top), N(rc.right), N(rc.bottom), KindOf(wid) });
}
void Window::SetCursor(Cursor curs) { ToHost(EditorOf(wid), Call::WindowSetCursor, { (static_cast<int>(curs) < 0 || static_cast<int>(curs) > 8) ? 0 : N(curs) }); }
PRectangle Window::GetMonitorRect(Point pt) { L(310); LPoint(pt); return monitorRectangle; }

ListBox::ListBox() noexcept = default;
ListBox::~ListBox() noexcept = default;
std::unique_ptr<ListBox> ListBox::Allocate() { return std::make_unique<OracleListBox>(); }

Menu::Menu() noexcept : mid{} {}
void Menu::CreatePopUp() { L(401); mid = reinterpret_cast<MenuID>(static_cast<intptr_t>(1)); }
void Menu::Destroy() noexcept { L(402); mid = nullptr; }
void Menu::Show(Point pt, const Window &w) {
	LPoint(pt);
	ToHost(EditorOf(w.GetID()), Call::MenuShow);
	Destroy();
}

}

extern "C" {

// Makes both editors anew, with popups or without, or with a null function only removes
// them.
void notex_editor_oracle_start(CallBack callBack_, double now, double step, unsigned int features, int quietMeasuring_, int quietFonts_, int divisions, int popups) {
	if (callBack_) {
		callBack = callBack_;
		defaultFontName = "Verdana";
		defaultFontSize = 8;
		pixelDivisions = divisions;
		surfaceFeatures = features;
		quietMeasuring = quietMeasuring_ != 0;
		quietFonts = quietFonts_ != 0;
		clockNow = now;
		clockStep = step;
		clientRectangle = PRectangle(0, 0, 300, 200);
		monitorRectangle = clientRectangle;
		visibleOrigin = Point();
		logValues.clear();
		for (size_t i = 0; i < editors.size(); i++) {
			makingEditor = static_cast<int>(i);
			if (popups)
				editors[i] = std::make_unique<OracleBase>(makingEditor);
			else
				editors[i] = std::make_unique<OracleEditor>(makingEditor);
		}
	} else {
		for (std::unique_ptr<OracleView> &editor : editors)
			editor.reset();
	}
}

intptr_t notex_editor_oracle_send(int editor, unsigned int message, uintptr_t wParam, intptr_t lParam) {
	OracleView &ed = *editors[editor];
	return Guarded(ed, [&]() { return ed.Send(static_cast<Message>(message), wParam, lParam); });
}

int64_t notex_editor_oracle_operate(int editor, int op, const int64_t *ints, const double *reals, const char *text, size_t length) {
	OracleView &ed = *editors[editor];
	return Guarded(ed, [&]() { return ed.Operate(op, ints, reals, std::string_view(text, length)); });
}

void notex_editor_oracle_state(int editor) {
	editors[editor]->LogState();
}

void notex_editor_oracle_push(double value) {
	logValues.push_back(value);
}

// The log since the last call, valid until something is logged again.
const double *notex_editor_oracle_take(size_t *length) {
	static std::vector<double> taken;
	taken.swap(logValues);
	logValues.clear();
	*length = taken.size();
	return taken.data();
}

// Loads a document through the interface that applications use, on either side.
void *notex_editor_oracle_load(void *loader, const char *data, size_t length) {
	ILoader *pload = static_cast<ILoader *>(loader);
	const size_t half = length / 2;
	if (pload->AddData(data, half) != 0 || pload->AddData(data + half, length - half) != 0) {
		pload->Release();
		return nullptr;
	}
	return pload->ConvertToDocument();
}

}
