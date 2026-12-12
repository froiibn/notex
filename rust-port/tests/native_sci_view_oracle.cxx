// Oracle for the Rust port of Scintilla's view layer (src/sci: geometry, surface,
// style, indicator, line_marker, xpm, view_style, position_cache). The originals
// Geometry, Style, Indicator, LineMarker, XPM, ViewStyle, PositionCache, UniqueString,
// Selection and the document layer are compiled unchanged beside this file; the build
// renames their namespace. Each run reads a script of integers, reals and text, drives
// the originals and returns a log of doubles. tests/sci_view_oracle_reference.rs runs
// the same scripts on the Rust port and compares the logs bit for bit.
//
// Both sides draw on the same recording surface with synthetic font metrics, so every
// surface call and its arguments is part of the log. Keep the two in step.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cmath>
#include <climits>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <map>
#include <set>
#include <forward_list>
#include <optional>
#include <algorithm>
#include <iterator>
#include <memory>
#include <mutex>

#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ILoader.h"
#include "ILexer.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/CharacterType.h"
#include "scintilla/src/CharacterCategoryMap.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/UniqueString.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/ContractionState.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/KeyMap.h"
#include "scintilla/src/Indicator.h"
#include "scintilla/src/XPM.h"
#include "scintilla/src/LineMarker.h"
#include "scintilla/src/Style.h"
#include "scintilla/src/ViewStyle.h"
#include "scintilla/src/CharClassify.h"
#include "scintilla/src/Decoration.h"
#include "scintilla/src/CaseFolder.h"
#include "scintilla/src/Document.h"
#include "scintilla/src/RESearch.h"
#include "scintilla/src/UniConversion.h"
#include "scintilla/src/DBCS.h"
#include "scintilla/src/Selection.h"
#include "scintilla/src/PositionCache.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

// The build defines SCI_OWNREGEX like the product, so Document.cxx leaves the factory
// to its host. This declaration is token for token the one in Document.cxx (the build
// renames BuiltinRegex there and here alike), whose member functions it uses.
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

std::vector<double> logValues;
std::vector<double> allocations;
std::string defaultFontName = "Verdana";
int defaultFontSize = 8;
int pixelDivisions = 1;

void L(double v) { logValues.push_back(v); }
void LI(int64_t v) { logValues.push_back(static_cast<double>(v)); }
void LRect(PRectangle rc) { L(rc.left); L(rc.top); L(rc.right); L(rc.bottom); }
void LColour(ColourRGBA c) { L(static_cast<double>(static_cast<uint32_t>(c.AsInteger()))); }
void LText(std::string_view t) {
	LI(static_cast<int64_t>(t.size()));
	for (const unsigned char c : t)
		LI(c);
}
void LFillStroke(FillStroke fs) { LColour(fs.fill.colour); LColour(fs.stroke.colour); L(fs.stroke.width); }

uint32_t Fnv(const unsigned char *data, size_t length, uint32_t hash = 2166136261U) {
	for (size_t i = 0; i < length; i++) {
		hash ^= data[i];
		hash *= 16777619U;
	}
	return hash;
}

template <typename T>
uint32_t FnvValue(T value, uint32_t hash) {
	unsigned char bytes[sizeof(T)];
	memcpy(bytes, &value, sizeof(T));
	return Fnv(bytes, sizeof(T), hash);
}

class RecordingFont : public Font {
public:
	std::string face;
	XYPOSITION size;
	int weight;
	bool italic;
	int quality;
	int technology;
	int characterSet;
	std::string locale;
	int stretch;
	uint32_t id;
	explicit RecordingFont(const FontParameters &fp) :
		face(fp.faceName ? fp.faceName : ""), size(fp.size), weight(static_cast<int>(fp.weight)), italic(fp.italic),
		quality(static_cast<int>(fp.extraFontFlag)), technology(static_cast<int>(fp.technology)),
		characterSet(static_cast<int>(fp.characterSet)), locale(fp.localeName ? fp.localeName : ""),
		stretch(static_cast<int>(fp.stretch)) {
		uint32_t h = Fnv(reinterpret_cast<const unsigned char *>(face.data()), face.size());
		h = FnvValue<uint8_t>(0, h);
		h = FnvValue<double>(size, h);
		h = FnvValue<int32_t>(weight, h);
		h = FnvValue<uint8_t>(italic, h);
		h = FnvValue<int32_t>(quality, h);
		h = FnvValue<int32_t>(technology, h);
		h = FnvValue<int32_t>(characterSet, h);
		h = Fnv(reinterpret_cast<const unsigned char *>(locale.data()), locale.size(), h);
		h = FnvValue<uint8_t>(0, h);
		h = FnvValue<int32_t>(stretch, h);
		id = h;
	}
};

double FontId(const Font *font) {
	return font ? static_cast<double>(static_cast<const RecordingFont *>(font)->id) : 0.0;
}

struct Metrics {
	double size = 10.0;
	int weight = 400;
	bool italic = false;
	int stretch = 5;
	bool mono = false;
};

Metrics MetricsOf(const Font *font) {
	Metrics m;
	if (font) {
		const RecordingFont *rf = static_cast<const RecordingFont *>(font);
		m.size = rf->size;
		m.weight = rf->weight;
		m.italic = rf->italic;
		m.stretch = rf->stretch;
		m.mono = rf->face.rfind("Mono", 0) == 0;
	}
	return m;
}

double ByteWidth(const Metrics &m, unsigned char b) {
	if (m.mono)
		return m.size * 0.625;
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
	return m.size * f + (m.italic ? 0.125 : 0.0);
}

class RecordingSurface : public Surface {
public:
	void Init(WindowID) override { L(100); }
	void Init(SurfaceID, WindowID) override { L(101); }
	std::unique_ptr<Surface> AllocatePixMap(int width, int height) override { L(102); LI(width); LI(height); return std::make_unique<RecordingSurface>(); }
	void SetMode(SurfaceMode mode) override { L(103); LI(mode.codePage); LI(mode.bidiR2L); }
	void Release() noexcept override { L(104); }
	int SupportsFeature(Supports feature) noexcept override { L(105); LI(static_cast<int>(feature)); return 1; }
	bool Initialised() override { L(106); return true; }
	int LogPixelsY() override { L(107); return 96; }
	int PixelDivisions() override { L(108); return pixelDivisions; }
	int DeviceHeightFont(int points) override { L(109); LI(points); return points * 4 / 3; }
	void LineDraw(Point start, Point end, Stroke stroke) override { L(1); L(start.x); L(start.y); L(end.x); L(end.y); LColour(stroke.colour); L(stroke.width); }
	void PolyLine(const Point *pts, size_t npts, Stroke stroke) override {
		L(2); LI(static_cast<int64_t>(npts));
		for (size_t i = 0; i < npts; i++) { L(pts[i].x); L(pts[i].y); }
		LColour(stroke.colour); L(stroke.width);
	}
	void Polygon(const Point *pts, size_t npts, FillStroke fillStroke) override {
		L(3); LI(static_cast<int64_t>(npts));
		for (size_t i = 0; i < npts; i++) { L(pts[i].x); L(pts[i].y); }
		LFillStroke(fillStroke);
	}
	void RectangleDraw(PRectangle rc, FillStroke fillStroke) override { L(4); LRect(rc); LFillStroke(fillStroke); }
	void RectangleFrame(PRectangle rc, Stroke stroke) override { L(5); LRect(rc); LColour(stroke.colour); L(stroke.width); }
	void FillRectangle(PRectangle rc, Fill fill) override { L(6); LRect(rc); LColour(fill.colour); }
	void FillRectangleAligned(PRectangle rc, Fill fill) override { L(7); LRect(rc); LColour(fill.colour); }
	void FillRectangle(PRectangle rc, Surface &) override { L(8); LRect(rc); }
	void RoundedRectangle(PRectangle rc, FillStroke fillStroke) override { L(9); LRect(rc); LFillStroke(fillStroke); }
	void AlphaRectangle(PRectangle rc, XYPOSITION cornerSize, FillStroke fillStroke) override { L(10); LRect(rc); L(cornerSize); LFillStroke(fillStroke); }
	void GradientRectangle(PRectangle rc, const std::vector<ColourStop> &stops, GradientOptions options) override {
		L(11); LRect(rc); LI(static_cast<int64_t>(stops.size()));
		for (const ColourStop &stop : stops) { L(stop.position); LColour(stop.colour); }
		LI(static_cast<int>(options));
	}
	void DrawRGBAImage(PRectangle rc, int width, int height, const unsigned char *pixelsImage) override {
		L(12); LRect(rc); LI(width); LI(height);
		const int64_t count = (width > 0 && height > 0) ? static_cast<int64_t>(width) * height * 4 : 0;
		LI(Fnv(pixelsImage, static_cast<size_t>(count)));
	}
	void Ellipse(PRectangle rc, FillStroke fillStroke) override { L(13); LRect(rc); LFillStroke(fillStroke); }
	void Stadium(PRectangle rc, FillStroke fillStroke, Ends ends) override { L(14); LRect(rc); LFillStroke(fillStroke); LI(static_cast<int>(ends)); }
	void Copy(PRectangle rc, Point from, Surface &) override { L(15); LRect(rc); L(from.x); L(from.y); }
	std::unique_ptr<IScreenLineLayout> Layout(const IScreenLine *) override { L(16); return {}; }

	void DrawTextCommon(int op, PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore) {
		L(op); LRect(rc); L(FontId(font_)); L(ybase); LText(text); LColour(fore);
	}
	void DrawTextNoClip(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override { DrawTextCommon(20, rc, font_, ybase, text, fore); LColour(back); }
	void DrawTextClipped(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override { DrawTextCommon(21, rc, font_, ybase, text, fore); LColour(back); }
	void DrawTextTransparent(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore) override { DrawTextCommon(22, rc, font_, ybase, text, fore); }
	void Measure(int op, const Font *font_, std::string_view text, XYPOSITION *positions) {
		L(op); L(FontId(font_)); LText(text);
		const Metrics m = MetricsOf(font_);
		double x = 0.0;
		for (size_t i = 0; i < text.size(); i++) {
			x += ByteWidth(m, static_cast<unsigned char>(text[i]));
			positions[i] = x;
		}
	}
	double Width(int op, const Font *font_, std::string_view text) {
		L(op); L(FontId(font_)); LText(text);
		const Metrics m = MetricsOf(font_);
		double x = 0.0;
		for (const char c : text)
			x += ByteWidth(m, static_cast<unsigned char>(c));
		return x;
	}
	void MeasureWidths(const Font *font_, std::string_view text, XYPOSITION *positions) override { Measure(23, font_, text, positions); }
	XYPOSITION WidthText(const Font *font_, std::string_view text) override { return Width(24, font_, text); }
	void DrawTextNoClipUTF8(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override { DrawTextCommon(25, rc, font_, ybase, text, fore); LColour(back); }
	void DrawTextClippedUTF8(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore, ColourRGBA back) override { DrawTextCommon(26, rc, font_, ybase, text, fore); LColour(back); }
	void DrawTextTransparentUTF8(PRectangle rc, const Font *font_, XYPOSITION ybase, std::string_view text, ColourRGBA fore) override { DrawTextCommon(27, rc, font_, ybase, text, fore); }
	void MeasureWidthsUTF8(const Font *font_, std::string_view text, XYPOSITION *positions) override { Measure(28, font_, text, positions); }
	XYPOSITION WidthTextUTF8(const Font *font_, std::string_view text) override { return Width(29, font_, text); }

	XYPOSITION Ascent(const Font *font_) override { L(30); L(FontId(font_)); const Metrics m = MetricsOf(font_); return m.size * 0.8 + (m.weight - 400) / 1000.0; }
	XYPOSITION Descent(const Font *font_) override { L(31); L(FontId(font_)); const Metrics m = MetricsOf(font_); return m.size * 0.25 + (m.italic ? 0.5 : 0.0); }
	XYPOSITION InternalLeading(const Font *font_) override { L(32); L(FontId(font_)); return MetricsOf(font_).size * 0.1; }
	XYPOSITION Height(const Font *font_) override { L(33); L(FontId(font_)); const Metrics m = MetricsOf(font_); return (m.size * 0.8 + (m.weight - 400) / 1000.0) + (m.size * 0.25 + (m.italic ? 0.5 : 0.0)); }
	XYPOSITION AverageCharWidth(const Font *font_) override { L(34); L(FontId(font_)); const Metrics m = MetricsOf(font_); return m.size * 0.55 + m.stretch * 0.1; }

	void SetClip(PRectangle rc) override { L(35); LRect(rc); }
	void PopClip() override { L(36); }
	void FlushCachedState() override { L(37); }
	void FlushDrawing() override { L(38); }
};

// Reads a script: integers, reals and text, each consumed in order.
struct Script {
	const int64_t *ints;
	size_t nInts;
	size_t iInt = 0;
	const double *reals;
	size_t nReals;
	size_t iReal = 0;
	const char *text;
	size_t nText;
	size_t iText = 0;
	int64_t I() { return iInt < nInts ? ints[iInt++] : 0; }
	int Int() { return static_cast<int>(I()); }
	bool B() { return I() != 0; }
	double R() { return iReal < nReals ? reals[iReal++] : 0.0; }
	PRectangle Rect() { const double l = R(); const double t = R(); const double r = R(); const double b = R(); return PRectangle(l, t, r, b); }
	ColourRGBA Colour() { return ColourRGBA(static_cast<int>(I())); }
	// Text of a length given by the next integer.
	std::string_view T() {
		const size_t length = static_cast<size_t>(I());
		const std::string_view sv(text + iText, std::min(length, nText - iText));
		iText += sv.size();
		return sv;
	}
};

std::shared_ptr<Font> FontFromScript(Script &s) {
	const std::string face(s.T());
	const double size = s.R();
	const FontWeight weight = static_cast<FontWeight>(s.Int());
	const bool italic = s.B();
	const std::string locale(s.T());
	const FontStretch stretch = static_cast<FontStretch>(s.Int());
	const FontParameters fp(face.c_str(), size, weight, italic, FontQuality::QualityDefault, Technology::Default, CharacterSet::Default, locale.c_str(), stretch);
	return Font::Allocate(fp);
}

// 1: geometry and colour functions.
void RunGeometry(Script &s) {
	const int count = s.Int();
	for (int i = 0; i < count; i++) {
		const int op = s.Int();
		switch (op) {
		case 0: {
			const PRectangle rc = s.Rect();
			const Edge edge = static_cast<Edge>(s.Int());
			const double position = s.R();
			LRect(Clamp(rc, edge, position));
			LRect(Side(rc, edge, position));
			break;
		}
		case 1: {
			const Interval a { s.R(), s.R() };
			const Interval b { s.R(), s.R() };
			const Interval r = Intersection(a, b);
			L(r.left); L(r.right);
			const PRectangle rc = s.Rect();
			LRect(Intersection(rc, b));
			LI(a.Intersects(b)); LI(a.Empty()); L(a.Width());
			LI(rc.Intersects(b)); LI(rc.Empty()); LI(rc.Contains(Point(a.left, a.right)));
			LI(rc.ContainsWholePixel(Point(a.left, a.right)));
			break;
		}
		case 2: {
			const double xy = s.R();
			const int divisions = s.Int();
			L(PixelAlign(xy, divisions)); L(PixelAlignFloor(xy, divisions)); L(PixelAlignCeil(xy, divisions));
			const PRectangle rc = s.Rect();
			LRect(PixelAlign(rc, divisions)); LRect(PixelAlignOutside(rc, divisions));
			const Point pt = PixelAlign(Point(xy, rc.top), divisions);
			L(pt.x); L(pt.y);
			break;
		}
		case 3: {
			const ColourRGBA a = s.Colour();
			const ColourRGBA b = s.Colour();
			const double proportion = s.R();
			LColour(a.MixedWith(b)); LColour(a.MixedWith(b, proportion));
			LColour(a.Opaque()); LColour(a.WithoutAlpha()); LI(a.IsOpaque());
			L(a.GetRedComponent()); L(a.GetGreenComponent()); L(a.GetBlueComponent()); L(a.GetAlphaComponent());
			const unsigned int alpha = static_cast<unsigned int>(s.I());
			LColour(ColourRGBA(a, alpha));
			LColour(ColourRGBA::FromIpRGB(static_cast<intptr_t>(s.I())));
			LColour(ColourRGBA::Grey(alpha, static_cast<unsigned int>(s.I())));
			break;
		}
		default:
			break;
		}
	}
}

// 2: indicator drawing.
void RunIndicator(Script &s) {
	RecordingSurface surface;
	// Read in order: the order of evaluation of constructor arguments is unspecified.
	const IndicatorStyle style = static_cast<IndicatorStyle>(s.Int());
	const ColourRGBA fore = s.Colour();
	const bool under = s.B();
	const int fillAlpha = s.Int();
	const int outlineAlpha = s.Int();
	Indicator indicator(style, fore, under, fillAlpha, outlineAlpha);
	indicator.sacHover.style = static_cast<IndicatorStyle>(s.Int());
	indicator.sacHover.fore = s.Colour();
	indicator.attributes = static_cast<IndicFlag>(s.Int());
	indicator.strokeWidth = s.R();
	const PRectangle rc = s.Rect();
	const PRectangle rcLine = s.Rect();
	const PRectangle rcCharacter = s.Rect();
	const Indicator::State state = s.B() ? Indicator::State::hover : Indicator::State::normal;
	const int value = s.Int();
	LI(indicator.IsDynamic()); LI(indicator.OverridesTextFore());
	indicator.Draw(&surface, rc, rcLine, rcCharacter, state, value);
}

std::vector<std::string> LinesFromScript(Script &s) {
	std::vector<std::string> lines;
	const int count = s.Int();
	for (int i = 0; i < count; i++)
		lines.emplace_back(s.T());
	return lines;
}

std::vector<const char *> Pointers(const std::vector<std::string> &lines) {
	std::vector<const char *> pointers;
	for (const std::string &line : lines)
		pointers.push_back(line.c_str());
	return pointers;
}

// 3: marker drawing.
void RunMarker(Script &s) {
	RecordingSurface surface;
	LineMarker marker;
	marker.markType = static_cast<MarkerSymbol>(s.Int());
	marker.fore = s.Colour();
	marker.back = s.Colour();
	marker.backSelected = s.Colour();
	marker.strokeWidth = s.R();
	marker.alpha = static_cast<Alpha>(s.Int());
	marker.layer = static_cast<Layer>(s.Int());
	const int image = s.Int();
	if (image == 1) {
		const std::string text(s.T());
		marker.SetXPM(text.c_str());
	} else if (image == 2) {
		const std::vector<std::string> lines = LinesFromScript(s);
		const std::vector<const char *> pointers = Pointers(lines);
		marker.SetXPM(pointers.data());
	} else if (image == 3) {
		const double width = s.R();
		const double height = s.R();
		const float scale = static_cast<float>(s.R());
		const std::string_view pixels = s.T();
		marker.SetRGBAImage(Point(width, height), scale, reinterpret_cast<const unsigned char *>(pixels.data()));
	}
	if (s.B())
		marker.markType = static_cast<MarkerSymbol>(s.Int());
	const std::shared_ptr<Font> font = FontFromScript(s);
	const PRectangle rcWhole = s.Rect();
	const LineMarker::FoldPart part = static_cast<LineMarker::FoldPart>(s.Int());
	const MarginType marginStyle = static_cast<MarginType>(s.Int());
	LColour(marker.BackWithAlpha());
	LI(static_cast<int>(marker.markType));
	const LineMarker copy(marker);
	copy.Draw(&surface, rcWhole, font.get(), part, marginStyle);
}

void LogXPM(const XPM &xpm, PRectangle rcDraw) {
	LI(xpm.GetWidth()); LI(xpm.GetHeight());
	for (int y = -1; y <= xpm.GetHeight(); y++)
		for (int x = -1; x <= xpm.GetWidth(); x++)
			LColour(xpm.PixelAt(x, y));
	RecordingSurface surface;
	XPM drawn(xpm);
	drawn.Draw(&surface, rcDraw);
	const RGBAImage image(xpm);
	LI(image.GetWidth()); LI(image.GetHeight()); LI(image.CountBytes());
	LI(Fnv(image.Pixels(), image.CountBytes() > 0 ? image.CountBytes() : 0));
	if (image.CountBytes() > 0) {
		std::vector<unsigned char> bgra(image.CountBytes());
		RGBAImage::BGRAFromRGBA(bgra.data(), image.Pixels(), image.CountBytes() / 4);
		LI(Fnv(bgra.data(), bgra.size()));
	}
}

// 4: XPM images.
void RunXPM(Script &s) {
	const PRectangle rcDraw = s.Rect();
	const int form = s.Int();
	if (form == 0) {
		const std::string text(s.T());
		try {
			const XPM xpm(text.c_str());
			LI(0);
			LogXPM(xpm, rcDraw);
		} catch (const std::exception &) {
			LI(1);
		}
	} else {
		const std::vector<std::string> lines = LinesFromScript(s);
		const std::vector<const char *> pointers = Pointers(lines);
		try {
			const XPM xpm(pointers.data());
			LI(0);
			LogXPM(xpm, rcDraw);
		} catch (const std::exception &) {
			LI(1);
		}
	}
	// RGBAImageSet
	RGBAImageSet set;
	LI(set.GetHeight()); LI(set.GetWidth());
	const int images = s.Int();
	for (int i = 0; i < images; i++) {
		const int ident = s.Int();
		const int width = s.Int();
		const int height = s.Int();
		set.AddImage(ident, std::make_unique<RGBAImage>(width, height, 1.0f, nullptr));
		LI(set.GetHeight()); LI(set.GetWidth());
		const RGBAImage *got = set.Get(s.Int());
		LI(got ? got->GetWidth() : -1);
	}
	set.Clear();
	LI(set.GetHeight()); LI(set.GetWidth());
}

void LogStyle(const Style &style) {
	LI(style.size); LI(static_cast<int>(style.weight)); LI(style.italic); LI(static_cast<int>(style.stretch));
	LI(static_cast<int>(style.characterSet)); LI(static_cast<int>(style.extraFontFlag)); LI(style.checkMonospaced);
	LText(style.fontName ? style.fontName : "<null>");
	L(style.ascent); L(style.descent); L(style.capitalHeight); L(style.aveCharWidth);
	L(style.monospaceCharacterWidth); L(style.spaceWidth); LI(style.monospaceASCII); LI(style.sizeZoomed);
	LColour(style.fore); LColour(style.back); LI(style.eolFilled); LI(style.underline);
	LI(static_cast<int>(style.caseForce)); LI(style.visible); LI(style.changeable); LI(style.hotspot);
	LText(style.invisibleRepresentation);
	L(FontId(style.font.get()));
}

void LogOptional(ColourOptional colour) {
	LI(colour.has_value());
	LColour(colour.value_or(ColourRGBA(0)));
}

constexpr int elementValues[] = { 0, 1, 2, 3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 40, 41, 50, 60, 61, 70, 71, 80, 81 };

void LogViewStyle(const ViewStyle &vs) {
	LI(static_cast<int64_t>(vs.styles.size()));
	for (const Style &style : vs.styles)
		LogStyle(style);
	LI(vs.nextExtendedStyle); LI(vs.largestMarkerHeight);
	for (const LineMarker &marker : vs.markers) {
		LI(static_cast<int>(marker.markType)); LColour(marker.fore); LColour(marker.back); LColour(marker.backSelected);
		LI(static_cast<int>(marker.layer)); LI(static_cast<int>(marker.alpha)); L(marker.strokeWidth);
	}
	for (const Indicator &indicator : vs.indicators) {
		LI(static_cast<int>(indicator.sacNormal.style)); LColour(indicator.sacNormal.fore);
		LI(static_cast<int>(indicator.sacHover.style)); LColour(indicator.sacHover.fore);
		LI(indicator.under); LI(indicator.fillAlpha); LI(indicator.outlineAlpha); LI(static_cast<int>(indicator.attributes)); L(indicator.strokeWidth);
	}
	LI(vs.indicatorsDynamic); LI(vs.indicatorsSetFore); LI(static_cast<int>(vs.technology));
	LI(vs.lineHeight); LI(vs.lineOverlap); L(vs.maxAscent); L(vs.maxDescent); L(vs.aveCharWidth); L(vs.spaceWidth); L(vs.tabWidth);
	LI(vs.selection.visible); LI(static_cast<int>(vs.selection.layer)); LI(vs.selection.eolFilled);
	LI(vs.controlCharSymbol); L(vs.controlCharWidth); LColour(vs.selbar); LColour(vs.selbarlight);
	LogOptional(vs.foldmarginColour); LogOptional(vs.foldmarginHighlightColour); LI(vs.hotspotUnderline);
	LI(vs.leftMarginWidth); LI(vs.rightMarginWidth); LI(vs.maskInLine); LI(vs.maskDrawInText); LI(vs.maskDrawWrapped);
	for (const MarginStyle &m : vs.ms) {
		LI(static_cast<int>(m.style)); LColour(m.back); LI(m.width); LI(m.mask); LI(m.sensitive); LI(static_cast<int>(m.cursor)); LI(m.ShowsFolding());
	}
	LI(vs.fixedColumnWidth); LI(vs.marginInside); LI(vs.textStart); LI(vs.zoomLevel);
	LI(static_cast<int>(vs.viewWhitespace)); LI(static_cast<int>(vs.tabDrawMode)); LI(vs.whitespaceSize);
	LI(static_cast<int>(vs.viewIndentationGuides)); LI(vs.viewEOL);
	LI(static_cast<int>(vs.caret.style)); LI(vs.caret.width);
	LI(static_cast<int>(vs.caretLine.layer)); LI(vs.caretLine.alwaysShow); LI(vs.caretLine.subLine); LI(vs.caretLine.frame);
	LI(vs.someStylesProtected); LI(vs.someStylesForceCase); LI(static_cast<int>(vs.extraFontFlag));
	LI(vs.extraAscent); LI(vs.extraDescent); LI(vs.marginStyleOffset);
	LI(static_cast<int>(vs.annotationVisible)); LI(vs.annotationStyleOffset);
	LI(static_cast<int>(vs.eolAnnotationVisible)); LI(vs.eolAnnotationStyleOffset);
	LI(vs.braceHighlightIndicatorSet); LI(vs.braceHighlightIndicator); LI(vs.braceBadLightIndicatorSet); LI(vs.braceBadLightIndicator);
	LI(static_cast<int>(vs.edgeState)); LI(vs.theEdge.column); LColour(vs.theEdge.colour);
	LI(static_cast<int64_t>(vs.theMultiEdge.size()));
	for (const EdgeProperties &edge : vs.theMultiEdge) {
		LI(edge.column); LColour(edge.colour);
	}
	LI(vs.marginNumberPadding); LI(vs.ctrlCharPadding); LI(vs.lastSegItalicsOffset); LI(vs.autocStyle);
	for (const int e : elementValues) {
		const Element element = static_cast<Element>(e);
		LogOptional(vs.ElementColour(element)); LColour(vs.ElementColourForced(element));
		LI(vs.ElementAllowsTranslucent(element)); LI(vs.ElementIsSet(element));
	}
	LI(static_cast<int>(vs.wrap.state)); LI(static_cast<int>(vs.wrap.visualFlags)); LI(static_cast<int>(vs.wrap.visualFlagsLocation));
	LI(vs.wrap.visualStartIndent); LI(static_cast<int>(vs.wrap.indentMode));
	LText(vs.localeName);
	// Queries
	LI(vs.ProtectionActive()); LI(vs.ExternalMarginWidth()); LI(vs.GetFrameWidth());
	for (int x = -40; x <= 60; x += 3)
		LI(vs.MarginFromLocation(Point(x, 0)));
	for (int i = 0; i < 8; i++) {
		const int marks = (i == 0) ? 0 : static_cast<int>(0x9E3779B9U * static_cast<unsigned int>(i));
		for (int flags = 0; flags < 4; flags++)
			LogOptional(vs.Background(marks, flags & 1, (flags & 2) != 0));
	}
	for (int flags = 0; flags < 4; flags++) {
		LI(vs.IsLineFrameOpaque(flags & 1, (flags & 2) != 0));
		LI(vs.DrawCaretInsideSelection(flags & 1, (flags & 2) != 0));
		LI(static_cast<int>(vs.CaretShapeForMode(flags & 1, (flags & 2) != 0)));
	}
	LI(vs.SelectionBackgroundDrawn()); LI(vs.SelectionTextDrawn()); LI(vs.WhitespaceBackgroundDrawn());
	LI(vs.WhiteSpaceVisible(false)); LI(vs.WhiteSpaceVisible(true)); LColour(vs.WrapColour());
	LI(vs.IsBlockCaretStyle()); LI(vs.IsCaretVisible(false)); LI(vs.IsCaretVisible(true));
	LI(vs.ValidStyle(0)); LI(vs.ValidStyle(vs.styles.size()));
}

std::string Name(Script &s) {
	return std::string(s.T());
}

// Find gives a style without a font name the first font of the map, which is ordered by
// name address. That is only defined while all names are the same, so otherwise name
// those styles before refreshing.
void NameNamelessStyles(ViewStyle &vs) {
	const char *first = nullptr;
	bool several = false;
	for (const Style &style : vs.styles) {
		if (style.fontName) {
			if (!first)
				first = style.fontName;
			else if (strcmp(first, style.fontName) != 0)
				several = true;
		}
	}
	if (!several)
		return;
	for (size_t i = 0; i < vs.styles.size(); i++) {
		if (!vs.styles[i].fontName)
			vs.SetStyleFontName(static_cast<int>(i), "Nameless");
	}
}

// 5: view style operations, refresh and snapshot.
void RunViewStyle(Script &s) {
	defaultFontName = Name(s);
	defaultFontSize = s.Int();
	pixelDivisions = s.Int();
	ViewStyle vs(static_cast<size_t>(s.I()));
	RecordingSurface surface;
	const int ops = s.Int();
	for (int i = 0; i < ops; i++) {
		const int op = s.Int();
		const size_t index = static_cast<size_t>(s.I());
		Style *style = index < vs.styles.size() ? &vs.styles[index] : nullptr;
		switch (op) {
		case 0: { const std::string name = Name(s); if (style) vs.SetStyleFontName(static_cast<int>(index), name.c_str()); break; }
		case 1: { const int v = s.Int(); if (style) style->size = v; break; }
		case 2: { const int v = s.Int(); if (style) style->weight = static_cast<FontWeight>(v); break; }
		case 3: { const bool v = s.B(); if (style) style->italic = v; break; }
		case 4: { const int v = s.Int(); if (style) style->stretch = static_cast<FontStretch>(v); break; }
		case 5: { const int v = s.Int(); if (style) style->characterSet = static_cast<CharacterSet>(v); break; }
		case 6: { const bool v = s.B(); if (style) style->checkMonospaced = v; break; }
		case 7: { const int v = s.Int(); if (style) style->caseForce = static_cast<Style::CaseForce>(v); break; }
		case 8: { const bool v = s.B(); if (style) style->visible = v; break; }
		case 9: { const bool v = s.B(); if (style) style->changeable = v; break; }
		case 10: { const ColourRGBA f = s.Colour(); const ColourRGBA b = s.Colour(); if (style) { style->fore = f; style->back = b; } break; }
		case 11: { const int m = s.Int(); const int w = s.Int(); const int mask = s.Int(); vs.ms[index % vs.ms.size()] = MarginStyle(static_cast<MarginType>(m), w, mask); break; }
		case 12: { const int t = s.Int(); vs.markers[index % vs.markers.size()].markType = static_cast<MarkerSymbol>(t); break; }
		case 13: { const int t = s.Int(); const ColourRGBA c = s.Colour(); Indicator &ind = vs.indicators[index % vs.indicators.size()]; ind.sacHover.style = static_cast<IndicatorStyle>(t); ind.sacHover.fore = c; break; }
		case 14: { const int t = s.Int(); const ColourRGBA c = s.Colour(); Indicator &ind = vs.indicators[index % vs.indicators.size()]; ind.SetStyle(static_cast<IndicatorStyle>(t)); ind.SetFore(c); break; }
		case 15: vs.extraAscent = s.Int(); vs.extraDescent = s.Int(); break;
		case 16: vs.zoomLevel = s.Int(); break;
		case 17: vs.controlCharSymbol = s.Int(); break;
		case 18: vs.marginInside = s.B(); vs.leftMarginWidth = s.Int(); vs.rightMarginWidth = s.Int(); break;
		case 19: vs.extraFontFlag = static_cast<FontQuality>(s.Int()); vs.technology = static_cast<Technology>(s.Int()); break;
		case 20: { const std::string name = Name(s); vs.SetFontLocaleName(name.c_str()); break; }
		case 21: vs.autocStyle = s.Int(); break;
		case 22: { const ColourRGBA c = s.Colour(); LI(vs.SetElementColour(static_cast<Element>(index), c)); break; }
		case 23: LI(vs.ResetElement(static_cast<Element>(index))); break;
		case 24: vs.SetElementRGB(static_cast<Element>(index), s.Int()); break;
		case 25: vs.SetElementAlpha(static_cast<Element>(index), s.Int()); break;
		case 26: { const ColourRGBA c = s.Colour(); LI(vs.SetElementBase(static_cast<Element>(index), c)); break; }
		case 27: { const uptr_t w = static_cast<uptr_t>(s.I()); const sptr_t l = static_cast<sptr_t>(s.I()); LI(vs.SetElementColourOptional(static_cast<Element>(index), w, l)); break; }
		case 28: LI(vs.SetWrapState(static_cast<Wrap>(s.Int()))); LI(vs.SetWrapVisualFlags(static_cast<WrapVisualFlag>(s.Int())));
			LI(vs.SetWrapVisualFlagsLocation(static_cast<WrapVisualLocation>(s.Int()))); LI(vs.SetWrapVisualStartIndent(s.Int()));
			LI(vs.SetWrapIndentMode(static_cast<WrapIndentMode>(s.Int()))); break;
		case 29: vs.caret.style = static_cast<CaretStyle>(s.Int()); vs.caret.width = s.Int(); break;
		case 30: vs.caretLine.layer = static_cast<Layer>(s.Int()); vs.caretLine.alwaysShow = s.B(); vs.caretLine.frame = s.Int(); break;
		case 31: LI(vs.AllocateExtendedStyles(s.Int())); break;
		case 32: vs.ReleaseAllExtendedStyles(); break;
		case 33: vs.ClearStyles(); break;
		case 34: vs.ResetDefaultStyle(); break;
		case 35: vs.EnsureStyle(index); break;
		case 36: { const int column = s.Int(); vs.AddMultiEdge(column, s.Colour()); break; }
		case 37: { const int layer = s.Int(); const ColourRGBA back = s.Colour(); LineMarker &m = vs.markers[index % vs.markers.size()]; m.layer = static_cast<Layer>(layer); m.back = back; break; }
		case 38: vs.viewWhitespace = static_cast<WhiteSpace>(s.Int()); vs.tabDrawMode = static_cast<TabDrawMode>(s.Int()); break;
		case 39: {
			// Refresh realises fonts in the order of its font map, which the original keys
			// by name address, so only the resulting state is compared.
			const size_t before = logValues.size();
			NameNamelessStyles(vs);
			vs.Refresh(surface, s.Int());
			logValues.resize(before);
			break;
		}
		case 40: vs.CalcLargestMarkerHeight(); break;
		case 41: vs.selection.layer = static_cast<Layer>(s.Int()); break;
		case 42: { const std::string text(s.T()); LineMarker &m = vs.markers[index % vs.markers.size()]; try { m.SetXPM(text.c_str()); } catch (const std::exception &) {} break; }
		case 43: { const double w = s.R(); const double h = s.R(); vs.markers[index % vs.markers.size()].SetRGBAImage(Point(w, h), 1.0f, nullptr); break; }
		default: break;
		}
	}
	LogViewStyle(vs);
	const ViewStyle copy(vs);
	LogViewStyle(copy);
}

std::vector<double> SortedAllocations() {
	std::vector<double> sorted = allocations;
	std::sort(sorted.begin(), sorted.end());
	return sorted;
}

struct TabStops : TabStopProvider {
	XYPOSITION NextTabstopPos(Sci::Line line, XYPOSITION x, XYPOSITION tabWidth) const noexcept override {
		return (std::floor((x + 2 + static_cast<double>(line % 3)) / tabWidth) + 1) * tabWidth;
	}
};

void LogLayout(const LineLayout &ll, Script &s) {
	LI(ll.lines); LI(ll.numCharsInLine); LI(ll.numCharsBeforeEOL); LI(ll.maxLineLength);
	for (int i = 0; i <= ll.numCharsInLine; i++)
		L(ll.GetPosition(i));
	for (int line = -1; line <= ll.lines; line++) {
		// LineLength reads outside its line starts for a negative line, and for
		// line == lines when the array is exactly full.
		LI(ll.LineStart(line)); LI((line >= 0 && line < ll.lines) ? ll.LineLength(line) : 0); LI(ll.LineLastVisible(line, LineLayout::Scope::visibleOnly));
		LI(ll.LineLastVisible(line, LineLayout::Scope::includeEnd));
		const Range r = ll.SubLineRange(line, LineLayout::Scope::includeEnd);
		LI(r.start); LI(r.end);
	}
	for (int pos = 0; pos <= ll.numCharsInLine; pos++) {
		for (int pe = 0; pe < 4; pe++) {
			LI(ll.SubLineFromPosition(pos, static_cast<PointEnd>(pe)));
			const Point pt = ll.PointFromPosition(pos, 17, static_cast<PointEnd>(pe));
			L(pt.x); L(pt.y);
		}
		LI(ll.InLine(pos, ll.SubLineFromPosition(pos, PointEnd::start)));
		L(ll.XInLine(pos));
	}
	L(ll.XInLine(ll.numCharsInLine + 3));
	LI(ll.EndLineStyle()); LI(ll.LastStyle());
	const int probes = s.Int();
	for (int i = 0; i < probes; i++) {
		const double x = s.R();
		const Sci::Position start = s.I();
		const Range range(start, s.I());
		LI(ll.FindBefore(x, range)); LI(ll.FindPositionFromX(x, range, false)); LI(ll.FindPositionFromX(x, range, true));
	}
}

struct SelectionFromScript {
	Selection sel;
	explicit SelectionFromScript(Script &s) {
		const int count = s.Int();
		for (int r = 0; r < count; r++) {
			const Sci::Position caretPosition = s.I();
			const SelectionPosition caret(caretPosition, s.I());
			const Sci::Position anchorPosition = s.I();
			const SelectionPosition anchor(anchorPosition, s.I());
			if (r == 0)
				sel.SetSelection(SelectionRange(caret, anchor));
			else
				sel.AddSelectionWithoutTrim(SelectionRange(caret, anchor));
		}
		const size_t main = static_cast<size_t>(s.I());
		if (main < sel.Count())
			sel.SetMain(main);
	}
};

// 6: line layout, wrapping, braces, screen lines and the break finder.
void RunLayout(Script &s) {
	defaultFontName = "Verdana";
	defaultFontSize = 8;
	pixelDivisions = 1;
	Document *pdoc = new Document(DocumentOption::Default);
	pdoc->AddRef();
	pdoc->SetDBCSCodePage(s.Int());
	const std::string_view text = s.T();
	pdoc->InsertString(0, text);
	const std::string_view styles = s.T();
	pdoc->StartStyling(0);
	pdoc->SetStyles(styles.size(), styles.data());
	const int decorations = s.Int();
	for (int i = 0; i < decorations; i++) {
		pdoc->DecorationSetCurrentIndicator(s.Int());
		const Sci::Position position = s.I();
		const int value = s.Int();
		pdoc->DecorationFillRange(position, value, s.I());
	}
	const Sci::Line line = s.I();
	const Sci::Position posLineStart = pdoc->LineStart(line);
	const Sci::Position posLineEnd = pdoc->LineStart(line + 1);
	const int lineLength = static_cast<int>(posLineEnd - posLineStart);
	const int numCharsBeforeEOL = static_cast<int>(pdoc->LineEnd(line) - posLineStart);

	ViewStyle vs;
	vs.tabDrawMode = static_cast<TabDrawMode>(s.Int());
	vs.tabWidth = s.R();
	vs.lastSegItalicsOffset = s.Int();
	const int italicStyle = s.Int();
	vs.styles[italicStyle].italic = true;
	vs.caret.style = static_cast<CaretStyle>(s.Int());
	const int foreIndicator = s.Int();
	vs.indicators[foreIndicator].sacNormal.style = IndicatorStyle::TextFore;
	vs.indicatorsSetFore = s.B();

	LineLayout ll(line, s.Int());
	ll.ReSet(line, std::max(lineLength, s.Int()));
	ll.numCharsInLine = lineLength;
	ll.numCharsBeforeEOL = numCharsBeforeEOL;
	ll.edgeColumn = s.Int();
	for (int i = 0; i < lineLength; i++) {
		ll.chars[i] = pdoc->CharAt(posLineStart + i);
		ll.styles[i] = pdoc->StyleIndexAt(posLineStart + i);
	}
	ll.chars[lineLength] = 0;
	ll.styles[lineLength] = static_cast<unsigned char>(s.Int());
	ll.ClearPositions();
	for (int i = 0; i < lineLength; i++)
		ll.SetValue(i, static_cast<XWidth>(s.R()));
	TabStops tabStops;
	ll.CalculatePositions(line, tabStops, vs);
	ll.wrapIndent = s.R();
	const int wrapState = s.Int();
	if (wrapState != 0)
		ll.WrapLine(pdoc, posLineStart, static_cast<Wrap>(wrapState), s.R());
	else
		ll.lines = 1;	// As EditView::LayoutLine does without wrapping
	ll.validity = LineLayout::ValidLevel::lines;
	LogLayout(ll, s);

	// Braces
	const Sci::Position braces[2] = { s.I(), s.I() };
	const char matchStyle = static_cast<char>(s.Int());
	const bool ignoreStyle = s.B();
	const ForwardRange rangeLine(posLineStart, posLineStart + lineLength);
	ll.SetBracesHighlight(rangeLine, braces, matchStyle, 7, ignoreStyle);
	LI(ll.xHighlightGuide); LI(ll.bracePreviousStyles[0]); LI(ll.bracePreviousStyles[1]);
	for (int i = 0; i <= lineLength; i++)
		LI(ll.styles[i]);
	ll.RestoreBracesHighlight(rangeLine, braces, ignoreStyle);
	LI(ll.xHighlightGuide);
	for (int i = 0; i <= lineLength; i++)
		LI(ll.styles[i]);

	// Screen lines
	ll.EnsureBidiData();
	for (int i = 0; i <= lineLength; i++) {
		ll.bidiData->widthReprs[i] = (i % 3 == 0) ? 0.0 : i * 0.5;
	}
	vs.lineHeight = 15;
	vs.ctrlCharPadding = 3;
	for (int subLine = 0; subLine < ll.lines; subLine++) {
		const ScreenLine screenLine(&ll, subLine, vs, 400.5, 2);
		LText(screenLine.Text()); LI(static_cast<int64_t>(screenLine.Length())); LI(static_cast<int64_t>(screenLine.RepresentationCount()));
		L(screenLine.Width()); L(screenLine.Height()); L(screenLine.TabWidth()); L(screenLine.TabWidthMinimumPixels());
		for (size_t p = 0; p < screenLine.Length(); p++)
			L(screenLine.RepresentationWidth(p));
		L(screenLine.TabPositionAfter(subLine * 13.5 + 2.25));
	}

	// Break finder
	SpecialRepresentations reprs;
	reprs.SetDefaultRepresentations(pdoc->dbcsCodePage);
	const int customReprs = s.Int();
	for (int i = 0; i < customReprs; i++) {
		const std::string_view bytes = s.T();
		const std::string_view value = s.T();
		reprs.SetRepresentation(bytes, value);
	}
	const SelectionFromScript selection(s);
	const BreakFinder::BreakFor breakFor = static_cast<BreakFinder::BreakFor>(s.Int());
	const XYPOSITION xStart = s.R();
	SingleByteWidths singles {};
	const int singleCount = s.Int();
	for (int i = 0; i < singleCount; i++) {
		const int b = s.Int();
		singles[b & 0xFF] = static_cast<XWidth>(s.R());
	}
	// As EditView does, once for each sub line with the sub line's range in the line.
	for (int subLine = 0; subLine < ll.lines; subLine++) {
		const ForwardRange lineRange(ll.SubLineRange(subLine, LineLayout::Scope::visibleOnly));
		BreakFinder bf(&ll, &selection.sel, lineRange, posLineStart, xStart, breakFor, pdoc, &reprs, &vs);
		int guard = 0;
		while (bf.More() && guard++ < 100000) {
			if (bf.SetNextSingleByteWidth(singles)) {
				LI(-1);
				continue;
			}
			const TextSegment ts = bf.Next();
			LI(ts.start); LI(ts.length); LI(ts.end());
			LText(ts.representation ? std::string_view(ts.representation->stringRep) : std::string_view("<none>"));
		}
	}
	for (int i = 0; i <= lineLength; i++)
		L(ll.GetPosition(i));
	pdoc->Release();
}

// 7: position cache.
void RunPositionCache(Script &s) {
	defaultFontName = "Verdana";
	defaultFontSize = 8;
	pixelDivisions = 1;
	ViewStyle vs;
	RecordingSurface surface;
	const int styled = s.Int();
	for (int i = 0; i < styled; i++) {
		const int index = s.Int();
		const std::string name = Name(s);
		vs.SetStyleFontName(index, name.c_str());
		vs.styles[index].checkMonospaced = s.B();
		vs.styles[index].size = s.Int();
	}
	NameNamelessStyles(vs);
	vs.Refresh(surface, 4);
	logValues.clear();
	std::unique_ptr<IPositionCache> cache = CreatePositionCache();
	const int ops = s.Int();
	std::vector<XYPOSITION> positions;
	for (int i = 0; i < ops; i++) {
		const int op = s.Int();
		if (op == 0) {
			const unsigned int styleNumber = static_cast<unsigned int>(s.I());
			const bool unicode = s.B();
			const std::string_view sv = s.T();
			positions.assign(sv.size() + 1, -1.0);
			cache->MeasureWidths(&surface, vs, styleNumber, unicode, sv, positions.data(), s.B());
			for (size_t p = 0; p < sv.size(); p++)
				L(positions[p]);
		} else if (op == 1) {
			cache->Clear();
		} else if (op == 2) {
			cache->SetSize(static_cast<size_t>(s.I()));
			LI(static_cast<int64_t>(cache->GetSize()));
		} else if (op == 3) {
			// Repeat a measurement many times to wrap the clock.
			const int repeat = s.Int();
			const unsigned int styleNumber = static_cast<unsigned int>(s.I());
			char buffer[16];
			for (int r = 0; r < repeat; r++) {
				const int length = snprintf(buffer, sizeof(buffer), "k%d", r);
				positions.assign(static_cast<size_t>(length) + 1, -1.0);
				const size_t before = logValues.size();
				cache->MeasureWidths(&surface, vs, styleNumber, false, std::string_view(buffer, length), positions.data(), false);
				// Keep the log small: only whether the surface was asked.
				const bool measured = logValues.size() != before;
				logValues.resize(before);
				LI(measured);
			}
		}
	}
}

// 8: line layout cache.
void RunLineLayoutCache(Script &s) {
	LineLayoutCache llc;
	std::map<const LineLayout *, int> ids;
	std::vector<std::shared_ptr<LineLayout>> keep;
	const int ops = s.Int();
	for (int i = 0; i < ops; i++) {
		const int op = s.Int();
		if (op == 0) {
			llc.SetLevel(static_cast<LineCache>(s.Int()));
		} else if (op == 1) {
			const Sci::Line lineNumber = s.I();
			const Sci::Line lineCaret = s.I();
			const int maxChars = s.Int();
			const int styleClock = s.Int();
			const Sci::Line linesOnScreen = s.I();
			const Sci::Line linesInDoc = s.I();
			std::shared_ptr<LineLayout> ll = llc.Retrieve(lineNumber, lineCaret, maxChars, styleClock, linesOnScreen, linesInDoc);
			const auto found = ids.find(ll.get());
			int id = 0;
			if (found == ids.end()) {
				id = static_cast<int>(ids.size()) + 1;
				ids[ll.get()] = id;
				keep.push_back(ll);
			} else {
				id = found->second;
			}
			LI(id); LI(ll->LineNumber()); LI(ll->maxLineLength); LI(static_cast<int>(ll->validity));
			ll->validity = static_cast<LineLayout::ValidLevel>(s.Int());
		} else if (op == 2) {
			llc.Invalidate(static_cast<LineLayout::ValidLevel>(s.Int()));
		} else if (op == 3) {
			llc.Deallocate();
		}
		LI(static_cast<int>(llc.GetLevel()));
		for (const std::shared_ptr<LineLayout> &ll : keep)
			LI(static_cast<int>(ll->validity));
	}
	SignificantLines significant { s.I(), s.I(), s.I(), static_cast<LineCache>(s.Int()) };
	for (Sci::Line line = -5; line < 60; line++)
		LI(significant.LineMayCache(line));
}

// 9: special representations.
void RunRepresentations(Script &s) {
	SpecialRepresentations reprs;
	const int ops = s.Int();
	for (int i = 0; i < ops; i++) {
		const int op = s.Int();
		const std::string_view bytes = s.T();
		switch (op) {
		case 0: reprs.SetRepresentation(bytes, s.T()); break;
		case 1: reprs.SetRepresentationAppearance(bytes, static_cast<RepresentationAppearance>(s.Int())); break;
		case 2: reprs.SetRepresentationColour(bytes, s.Colour()); break;
		case 3: reprs.ClearRepresentation(bytes); break;
		case 4: reprs.SetDefaultRepresentations(s.Int()); break;
		case 5: reprs.Clear(); break;
		default: break;
		}
		const Representation *got = reprs.GetRepresentation(bytes);
		const Representation *fromCharacter = reprs.RepresentationFromCharacter(bytes);
		for (const Representation *r : { got, fromCharacter }) {
			LI(r != nullptr);
			if (r) {
				LText(r->stringRep); LI(static_cast<int>(r->appearance)); LColour(r->colour);
			}
		}
		LI(reprs.ContainsCrLf());
	}
	for (int ch = 0; ch < 256; ch++)
		LI(reprs.MayContain(static_cast<unsigned char>(ch)));
	for (int ch = 0; ch < 34; ch++)
		LText(ControlCharacterString(static_cast<unsigned char>(ch)));
	for (int ch = 0; ch < 256; ch += 17) {
		char hexits[4];
		Hexits(hexits, ch);
		LText(hexits);
	}
}

}

namespace Scintilla::Internal {

std::shared_ptr<Font> Font::Allocate(const FontParameters &fp) {
	std::shared_ptr<RecordingFont> font = std::make_shared<RecordingFont>(fp);
	allocations.push_back(font->id);
	return font;
}

namespace Platform {

void DebugPrintf(const char *, ...) noexcept {
}

void Assert(const char *, const char *, int) noexcept {
}

ColourRGBA Chrome() {
	return ColourRGBA(0xF0, 0xF0, 0xF0);
}

ColourRGBA ChromeHighlight() {
	return ColourRGBA(0xFF, 0xFF, 0xFF);
}

const char *DefaultFont() {
	return defaultFontName.c_str();
}

int DefaultFontSize() {
	return defaultFontSize;
}

unsigned int DoubleClickTime() {
	return 500;
}

}

}

extern "C" {

// Runs one script and returns 0, or 1 when the original threw. The log and the sorted
// font allocations are read with notex_view_oracle_log.
int notex_view_oracle_run(int kind, const int64_t *ints, size_t nInts, const double *reals, size_t nReals, const char *text, size_t nText) {
	logValues.clear();
	allocations.clear();
	Script s { ints, nInts, 0, reals, nReals, 0, text, nText, 0 };
	try {
		switch (kind) {
		case 0: pixelDivisions = s.Int(); break;
		case 1: RunGeometry(s); break;
		case 2: RunIndicator(s); break;
		case 3: RunMarker(s); break;
		case 4: RunXPM(s); break;
		case 5: RunViewStyle(s); break;
		case 6: RunLayout(s); break;
		case 7: RunPositionCache(s); break;
		case 8: RunLineLayoutCache(s); break;
		case 9: RunRepresentations(s); break;
		default: break;
		}
	} catch (const std::exception &) {
		return 1;
	}
	allocations = SortedAllocations();
	return 0;
}

const double *notex_view_oracle_log(int which, size_t *length) {
	const std::vector<double> &values = which == 0 ? logValues : allocations;
	*length = values.size();
	return values.data();
}

}
