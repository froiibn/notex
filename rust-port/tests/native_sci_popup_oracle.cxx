// Oracle for the Rust port of Scintilla's completion list and call tip (src/sci:
// auto_complete, call_tip, platform_window). The originals AutoComplete, CallTip,
// CharacterType and Geometry are compiled unchanged beside this file; the build renames
// their namespace. Each run reads a script of integers, reals and text, drives the
// originals and returns a log of doubles. tests/sci_popup_oracle_reference.rs runs the
// same scripts on the Rust port and compares the logs bit for bit.
//
// The window and the list box are fakes that log every call. The list box reads its
// list the way the Win32 one does (ListBoxX::SetList). The surface logs and measures
// like the one in native_sci_view_oracle.cxx. Keep the sides in step.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cmath>
#include <cassert>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <optional>
#include <algorithm>
#include <memory>

#include "ScintillaTypes.h"
#include "ScintillaMessages.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/AutoComplete.h"
#include "scintilla/src/CallTip.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

namespace {

std::vector<double> logValues;
// Handles given to windows, counted from 1 in each run.
intptr_t lastWindow = 0;
// What GetClientPosition answers.
PRectangle clientPosition;
// The number of items the list box accepts.
size_t listLimit = SIZE_MAX;

void L(double v) { logValues.push_back(v); }
void LI(int64_t v) { logValues.push_back(static_cast<double>(v)); }
void LRect(PRectangle rc) { L(rc.left); L(rc.top); L(rc.right); L(rc.bottom); }
void LColour(ColourRGBA c) { L(static_cast<double>(static_cast<uint32_t>(c.AsInteger()))); }
void LColour(std::optional<ColourRGBA> c) { LI(c.has_value()); if (c) LColour(*c); }
void LText(std::string_view t) {
	LI(static_cast<int64_t>(t.size()));
	for (const unsigned char c : t)
		LI(c);
}
void LWindow(const Window &w) { LI(reinterpret_cast<intptr_t>(w.GetID())); }

uint32_t Fnv(const void *data, size_t length, uint32_t hash) {
	const unsigned char *bytes = static_cast<const unsigned char *>(data);
	for (size_t i = 0; i < length; i++) {
		hash ^= bytes[i];
		hash *= 16777619U;
	}
	return hash;
}

template <typename T>
uint32_t FnvValue(T value, uint32_t hash) { return Fnv(&value, sizeof(T), hash); }

// The fonts and metrics of native_sci_view_oracle.cxx.
class RecordingFont : public Font {
public:
	std::string face;
	double size;
	int weight;
	bool italic;
	int stretch;
	uint32_t id;
	RecordingFont(std::string_view face_, double size_, int weight_, bool italic_, std::string_view locale, int stretch_) :
		face(face_), size(size_), weight(weight_), italic(italic_), stretch(stretch_) {
		uint32_t h = Fnv(face.data(), face.size(), 2166136261U);
		h = FnvValue<uint8_t>(0, h);
		h = FnvValue<double>(size, h);
		h = FnvValue<int32_t>(weight, h);
		h = FnvValue<uint8_t>(italic, h);
		h = FnvValue<int32_t>(static_cast<int>(FontQuality::QualityDefault), h);
		h = FnvValue<int32_t>(static_cast<int>(Technology::Default), h);
		h = FnvValue<int32_t>(static_cast<int>(CharacterSet::Default), h);
		h = Fnv(locale.data(), locale.size(), h);
		h = FnvValue<uint8_t>(0, h);
		h = FnvValue<int32_t>(stretch, h);
		id = h;
	}
};

struct Metrics {
	double size = 10.0;
	int weight = 400;
	bool italic = false;
	int stretch = 5;
	bool mono = false;
	explicit Metrics(const Font *font) {
		if (const RecordingFont *rf = static_cast<const RecordingFont *>(font)) {
			size = rf->size;
			weight = rf->weight;
			italic = rf->italic;
			stretch = rf->stretch;
			mono = rf->face.rfind("Mono", 0) == 0;
		}
	}
	double ByteWidth(unsigned char b) const {
		if (mono)
			return size * 0.625;
		double f = 0.375;
		if (b == ' ')
			f = 0.3125;
		else if (b == '\t')
			f = 0.5;
		else if (b >= '0' && b <= '9')
			f = 0.5625;
		else if (b >= 'A' && b <= 'Z')
			f = 0.6875;
		else if (b >= 'a' && b <= 'z')
			f = 0.5;
		else if (b < 0x20)
			f = 0.25;
		else if (b >= 0x80)
			f = 0.4375 + (b & 7) * 0.0625;
		return size * f + (italic ? 0.125 : 0.0);
	}
	double Ascent() const { return size * 0.8 + (weight - 400) / 1000.0; }
	double Descent() const { return size * 0.25 + (italic ? 0.5 : 0.0); }
};

double FontId(const Font *font) {
	return font ? static_cast<double>(static_cast<const RecordingFont *>(font)->id) : 0.0;
}

// The calls CallTip makes are logged with the codes of native_sci_view_oracle.cxx. Any
// other call logs -1, which the port's surface never does.
class RecordingSurface : public Surface {
	static void Unexpected() { L(-1); }
public:
	void Init(WindowID) override { Unexpected(); }
	void Init(SurfaceID, WindowID) override { Unexpected(); }
	std::unique_ptr<Surface> AllocatePixMap(int, int) override { Unexpected(); return {}; }
	void SetMode(SurfaceMode) override { Unexpected(); }
	void Release() noexcept override { Unexpected(); }
	int SupportsFeature(Supports) noexcept override { Unexpected(); return 1; }
	bool Initialised() override { Unexpected(); return true; }
	int LogPixelsY() override { Unexpected(); return 96; }
	int PixelDivisions() override { Unexpected(); return 1; }
	int DeviceHeightFont(int points) override { Unexpected(); return points; }
	void LineDraw(Point, Point, Stroke) override { Unexpected(); }
	void PolyLine(const Point *, size_t, Stroke) override { Unexpected(); }
	void Polygon(const Point *pts, size_t npts, FillStroke fillStroke) override {
		L(3); LI(static_cast<int64_t>(npts));
		for (size_t i = 0; i < npts; i++) { L(pts[i].x); L(pts[i].y); }
		LColour(fillStroke.fill.colour); LColour(fillStroke.stroke.colour); L(fillStroke.stroke.width);
	}
	void RectangleDraw(PRectangle, FillStroke) override { Unexpected(); }
	void RectangleFrame(PRectangle, Stroke) override { Unexpected(); }
	void FillRectangle(PRectangle rc, Fill fill) override { L(6); LRect(rc); LColour(fill.colour); }
	void FillRectangleAligned(PRectangle, Fill) override { Unexpected(); }
	void FillRectangle(PRectangle, Surface &) override { Unexpected(); }
	void RoundedRectangle(PRectangle, FillStroke) override { Unexpected(); }
	void AlphaRectangle(PRectangle, XYPOSITION, FillStroke) override { Unexpected(); }
	void GradientRectangle(PRectangle, const std::vector<ColourStop> &, GradientOptions) override { Unexpected(); }
	void DrawRGBAImage(PRectangle, int, int, const unsigned char *) override { Unexpected(); }
	void Ellipse(PRectangle, FillStroke) override { Unexpected(); }
	void Stadium(PRectangle, FillStroke, Ends) override { Unexpected(); }
	void Copy(PRectangle, Point, Surface &) override { Unexpected(); }
	std::unique_ptr<IScreenLineLayout> Layout(const IScreenLine *) override { Unexpected(); return {}; }

	void DrawTextNoClip(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextClipped(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextTransparent(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore) override {
		L(22); LRect(rc); L(FontId(font_)); L(ybase); LText(text); LColour(fore);
	}
	void MeasureWidths(const Font *, std::string_view, XYPOSITION *) override { Unexpected(); }
	XYPOSITION WidthText(const Font *font_, std::string_view text) override {
		L(24); L(FontId(font_)); LText(text);
		const Metrics m(font_);
		double x = 0.0;
		for (const char c : text)
			x += m.ByteWidth(static_cast<unsigned char>(c));
		return x;
	}
	void DrawTextNoClipUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextClippedUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA, ColourRGBA) override { Unexpected(); }
	void DrawTextTransparentUTF8(PRectangle, const Font *, XYPOSITION, std::string_view, ColourRGBA) override { Unexpected(); }
	void MeasureWidthsUTF8(const Font *, std::string_view, XYPOSITION *) override { Unexpected(); }
	XYPOSITION WidthTextUTF8(const Font *, std::string_view) override { Unexpected(); return 0; }

	XYPOSITION Ascent(const Font *font_) override { L(30); L(FontId(font_)); return Metrics(font_).Ascent(); }
	XYPOSITION Descent(const Font *font_) override { L(31); L(FontId(font_)); return Metrics(font_).Descent(); }
	XYPOSITION InternalLeading(const Font *font_) override { L(32); L(FontId(font_)); return Metrics(font_).size * 0.1; }
	XYPOSITION Height(const Font *font_) override { L(33); L(FontId(font_)); const Metrics m(font_); return m.Ascent() + m.Descent(); }
	XYPOSITION AverageCharWidth(const Font *) override { Unexpected(); return 8; }

	void SetClip(PRectangle) override { Unexpected(); }
	void PopClip() override { Unexpected(); }
	void FlushCachedState() override { Unexpected(); }
	void FlushDrawing() override { Unexpected(); }
};

// A list box in memory. As in ListBoxX::SetList, an item's text ends at the last type
// separator in it, not the first.
class RecordingListBox : public ListBox {
public:
	std::vector<std::string> items;
	int selection = -1;

	void SetFont(const Font *) override { L(200); }
	void Create(Window &parent, int ctrlID, Point location, int lineHeight, bool unicodeMode, Technology technology) override {
		L(201); LWindow(parent); LI(ctrlID); L(location.x); L(location.y); LI(lineHeight); LI(unicodeMode); LI(static_cast<int>(technology));
		wid = reinterpret_cast<WindowID>(++lastWindow);
	}
	void SetAverageCharWidth(int) override { L(202); }
	void SetVisibleRows(int) override { L(203); }
	int GetVisibleRows() const override { L(204); return 9; }
	PRectangle GetDesiredRect() override { L(205); return PRectangle(); }
	int CaretFromEdge() override { L(206); return 0; }
	void Clear() noexcept override { L(207); items.clear(); selection = -1; }
	void Append(char *, int) override { L(-1); }
	int Length() override { L(208); return static_cast<int>(items.size()); }
	void Select(int n) override { L(209); LI(n); selection = n; }
	int GetSelection() override { L(210); return selection; }
	int Find(const char *) override { L(-1); return -1; }
	std::string GetValue(int n) override {
		L(211); LI(n);
		return static_cast<size_t>(n) < items.size() ? items[n] : std::string();
	}
	void RegisterImage(int, const char *) override { L(212); }
	void RegisterRGBAImage(int, int, int, const unsigned char *) override { L(213); }
	void ClearRegisteredImages() override { L(214); }
	void SetDelegate(IListBoxDelegate *) override { L(215); }
	void SetList(const char *list, char separator, char typesep) override {
		L(216); LText(list); LI(static_cast<unsigned char>(separator)); LI(static_cast<unsigned char>(typesep));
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
		if (items.size() > listLimit)
			items.resize(listLimit);
	}
	void SetOptions(ListOptions options) override {
		L(217); LColour(options.fore); LColour(options.back); LColour(options.foreSelected); LColour(options.backSelected);
		LI(static_cast<int>(options.options)); L(options.imageScale);
	}
};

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
	char Char() { return static_cast<char>(I()); }
	double R() { return iReal < nReals ? reals[iReal++] : 0.0; }
	Point Pt() { const double x = R(); const double y = R(); return Point(x, y); }
	PRectangle Rect() { const double l = R(); const double t = R(); const double r = R(); const double b = R(); return PRectangle(l, t, r, b); }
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

// Reading private members for the state snapshots: access is not checked in an explicit
// instantiation, so the original headers stay unchanged.
template <typename Tag, typename Tag::type Member>
struct Private {
	friend typename Tag::type PointerTo(Tag) { return Member; }
};
#define PRIVATE_MEMBER(Tag, Class, Type, member) \
	struct Tag { using type = Type Class::*; friend type PointerTo(Tag); }; \
	template struct Private<Tag, &Class::member>;
PRIVATE_MEMBER(AcSortMatrix, AutoComplete, std::vector<int>, sortMatrix)
PRIVATE_MEMBER(CtHighlight, CallTip, Chunk, highlight)
PRIVATE_MEMBER(CtVal, CallTip, std::string, val)
PRIVATE_MEMBER(CtRectUp, CallTip, PRectangle, rectUp)
PRIVATE_MEMBER(CtRectDown, CallTip, PRectangle, rectDown)
PRIVATE_MEMBER(CtLineHeight, CallTip, int, lineHeight)
PRIVATE_MEMBER(CtOffsetMain, CallTip, int, offsetMain)
PRIVATE_MEMBER(CtTabSize, CallTip, int, tabSize)
PRIVATE_MEMBER(CtAbove, CallTip, bool, above)

void LogAutoComplete(const AutoComplete &ac) {
	LI(ac.Active());
	LI(static_cast<unsigned char>(ac.GetSeparator())); LI(static_cast<unsigned char>(ac.GetTypesep()));
	const std::vector<int> &sortMatrix = ac.*PointerTo(AcSortMatrix());
	LI(static_cast<int64_t>(sortMatrix.size()));
	for (const int index : sortMatrix)
		LI(index);
	LI(ac.ignoreCase); LI(ac.chooseSingle); LI(static_cast<int>(ac.options)); L(ac.imageScale);
	LI(ac.posStart); LI(ac.startLen); LI(ac.cancelAtStartPos); LI(ac.autoHide); LI(ac.dropRestOfWord);
	LI(static_cast<int>(ac.ignoreCaseBehaviour)); LI(ac.widthLBDefault); LI(ac.heightLBDefault); LI(static_cast<int>(ac.autoSort));
	const RecordingListBox *lb = static_cast<const RecordingListBox *>(ac.lb.get());
	LWindow(*lb); LI(static_cast<int64_t>(lb->items.size())); LI(lb->selection);
}

// 1: the completion list.
void RunAutoComplete(Script &s) {
	AutoComplete ac;
	LogAutoComplete(ac);
	const int ops = s.Int();
	for (int i = 0; i < ops; i++) {
		switch (s.Int()) {
		case 0: {
			Window parent;
			parent = reinterpret_cast<WindowID>(static_cast<intptr_t>(s.I()));
			const int ctrlID = s.Int();
			const Sci::Position position = s.I();
			const Point location = s.Pt();
			const Sci::Position startLen = s.I();
			const int lineHeight = s.Int();
			const bool unicodeMode = s.B();
			const Technology technology = static_cast<Technology>(s.Int());
			ListOptions options;
			options.fore = s.ColourOptional();
			options.back = s.ColourOptional();
			options.foreSelected = s.ColourOptional();
			options.backSelected = s.ColourOptional();
			options.options = ac.options;
			options.imageScale = ac.imageScale;
			ac.Start(parent, ctrlID, position, location, startLen, lineHeight, unicodeMode, technology, options);
			break;
		}
		case 1: ac.SetList(s.T().c_str()); break;
		case 2: ac.Select(s.T().c_str()); break;
		case 3: ac.Move(s.Int()); break;
		case 4: ac.Show(s.B()); break;
		case 5: ac.Cancel(); break;
		case 6: ac.SetStopChars(s.T().c_str()); break;
		case 7: ac.SetFillUpChars(s.T().c_str()); break;
		case 8: ac.SetSeparator(s.Char()); break;
		case 9: ac.SetTypesep(s.Char()); break;
		case 10: ac.autoSort = static_cast<Ordering>(s.Int()); break;
		case 11: ac.ignoreCase = s.B(); ac.ignoreCaseBehaviour = static_cast<CaseInsensitiveBehaviour>(s.Int()); break;
		case 12:
			ac.chooseSingle = s.B(); ac.options = static_cast<AutoCompleteOption>(s.Int()); ac.imageScale = static_cast<float>(s.Int()) / 100.0f;
			ac.cancelAtStartPos = s.B(); ac.autoHide = s.B(); ac.dropRestOfWord = s.B(); ac.widthLBDefault = s.Int(); ac.heightLBDefault = s.Int();
			break;
		case 13: LI(ac.GetSelection()); LText(ac.GetValue(s.Int())); break;
		case 14:
			for (int ch = 0; ch < 256; ch++) {
				LI(ac.IsStopChar(static_cast<char>(ch))); LI(ac.IsFillUpChar(static_cast<char>(ch)));
			}
			break;
		case 15: listLimit = static_cast<size_t>(s.I()); break;
		default: break;
		}
		LogAutoComplete(ac);
	}
}

void LogCallTip(const CallTip &ct) {
	const Chunk highlight = ct.*PointerTo(CtHighlight());
	L(static_cast<double>(highlight.start)); L(static_cast<double>(highlight.end));
	LText(ct.*PointerTo(CtVal()));
	LRect(ct.*PointerTo(CtRectUp())); LRect(ct.*PointerTo(CtRectDown()));
	LI(ct.*PointerTo(CtLineHeight())); LI(ct.*PointerTo(CtOffsetMain())); LI(ct.*PointerTo(CtTabSize())); LI(ct.*PointerTo(CtAbove()));
	LI(ct.UseStyleCallTip());
	LWindow(ct.wCallTip); LI(ct.inCallTipMode); LI(ct.posStartCallTip);
	LColour(ct.colourBG); LColour(ct.colourUnSel); LColour(ct.colourSel); LColour(ct.colourShade); LColour(ct.colourLight);
	LI(ct.codePage); LI(ct.clickPlace);
	LI(ct.insetX); LI(ct.widthArrow); LI(ct.borderHeight); LI(ct.verticalOffset);
}

std::shared_ptr<Font> FontFromScript(Script &s) {
	const std::string face = s.T();
	const double size = s.R();
	const int weight = s.Int();
	const bool italic = s.B();
	const std::string locale = s.T();
	const int stretch = s.Int();
	return std::make_shared<RecordingFont>(face, size, weight, italic, locale, stretch);
}

// 2: the call tip.
void RunCallTip(Script &s) {
	CallTip ct;
	LogCallTip(ct);
	RecordingSurface surface;
	const int ops = s.Int();
	for (int i = 0; i < ops; i++) {
		switch (s.Int()) {
		case 0: {
			const Sci::Position pos = s.I();
			const Point pt = s.Pt();
			const int textHeight = s.Int();
			const std::string defn = s.T();
			const int codePage = s.Int();
			std::shared_ptr<Font> font;
			if (s.B())
				font = FontFromScript(s);
			LRect(ct.CallTipStart(pos, pt, textHeight, defn.c_str(), codePage, &surface, font));
			break;
		}
		case 1: ct.PaintCT(&surface); break;
		case 2: {
			// At a point, or near a corner of the rectangle of an arrow.
			const int base = s.Int();
			const bool right = s.B();
			const bool bottom = s.B();
			Point pt = s.Pt();
			if (base != 0) {
				const PRectangle rc = base == 1 ? ct.*PointerTo(CtRectUp()) : ct.*PointerTo(CtRectDown());
				pt = pt + Point(right ? rc.right : rc.left, bottom ? rc.bottom : rc.top);
			}
			ct.MouseClick(pt);
			break;
		}
		case 3: ct.CallTipCancel(); break;
		case 4: {
			const size_t start = static_cast<size_t>(s.I());
			const size_t end = static_cast<size_t>(s.I());
			ct.SetHighlight(start, end);
			break;
		}
		case 5: ct.SetTabSize(s.Int()); break;
		case 6: ct.SetPosition(s.B()); break;
		case 7: {
			const ColourRGBA fore = s.Colour();
			const ColourRGBA back = s.Colour();
			ct.SetForeBack(fore, back);
			break;
		}
		case 8: ct.colourSel = s.Colour(); ct.colourShade = s.Colour(); ct.colourLight = s.Colour(); break;
		case 9: ct.insetX = s.Int(); ct.widthArrow = s.Int(); ct.borderHeight = s.Int(); ct.verticalOffset = s.Int(); break;
		case 10: ct.wCallTip = reinterpret_cast<WindowID>(++lastWindow); break;
		case 11: clientPosition = s.Rect(); break;
		default: break;
		}
		LogCallTip(ct);
	}
}

// 3: the list a sorting completion list gives its list box, as text alone. Used where
// the order of equal words belongs to std::sort.
void RunSort(Script &s) {
	AutoComplete ac;
	ac.autoSort = Ordering::PerformSort;
	ac.ignoreCase = s.B();
	ac.SetSeparator(s.Char());
	ac.SetTypesep(s.Char());
	const std::string list = s.T();
	logValues.clear();
	ac.SetList(list.c_str());
}

}

namespace Scintilla::Internal {

Window::~Window() noexcept = default;

void Window::Destroy() noexcept {
	L(300); LWindow(*this);
	wid = nullptr;
}

PRectangle Window::GetClientPosition() const {
	L(301); LWindow(*this);
	return clientPosition;
}

void Window::Show(bool show) {
	L(302); LWindow(*this); LI(show);
}

void Window::InvalidateAll() {
	L(303); LWindow(*this);
}

ListBox::ListBox() noexcept = default;
ListBox::~ListBox() noexcept = default;

std::unique_ptr<ListBox> ListBox::Allocate() {
	return std::make_unique<RecordingListBox>();
}

namespace Platform {

void Assert(const char *, const char *, int) noexcept {
}

}

}

extern "C" {

// Runs one script and returns its log, which the next run replaces.
const double *notex_popup_oracle_run(int kind, const int64_t *ints, size_t nInts, const double *reals, size_t nReals, const char *text, size_t nText, size_t *length) {
	logValues.clear();
	lastWindow = 0;
	clientPosition = PRectangle();
	listLimit = SIZE_MAX;
	Script s { ints, nInts, reals, nReals, text, nText };
	switch (kind) {
	case 1: RunAutoComplete(s); break;
	case 2: RunCallTip(s); break;
	case 3: RunSort(s); break;
	default: break;
	}
	*length = logValues.size();
	return logValues.data();
}

}
