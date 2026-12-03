// Compare Rust fold marker surface commands with the original.

#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Position.h"
#include "XPM.h"
#include "LineMarker.h"
#undef SCINTILLATYPES_H
#undef GEOMETRY_H
#undef PLATFORM_H
#undef PLAT_WIN
#undef XPM_H
#undef LINEMARKER_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/Geometry.h"
#include "Platform.h"
#include "XPM.h"
#include "../../scintilla/src/LineMarker.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

#define FOLD_MARKER_TYPES(Name, Engine, Style) \
	struct Name { \
		using Surface = Engine::Surface; \
		using SurfaceMode = Engine::SurfaceMode; \
		using Support = Style::Supports; \
		using Point = Engine::Point; \
		using Rectangle = Engine::PRectangle; \
		using Font = Engine::Font; \
		using Stroke = Engine::Stroke; \
		using Fill = Engine::Fill; \
		using FillStroke = Engine::FillStroke; \
		using Colour = Engine::ColourRGBA; \
		using ColourStop = Engine::ColourStop; \
		using ScreenLine = Engine::IScreenLine; \
		using ScreenLineLayout = Engine::IScreenLineLayout; \
	}

FOLD_MARKER_TYPES(PortTypes, Port, Scintilla);
FOLD_MARKER_TYPES(OriginalTypes, Original, NotexReferenceScintilla);
#undef FOLD_MARKER_TYPES

struct Drawing {
	char kind;
	std::vector<double> coordinates;
	std::vector<int> colours;
	std::vector<unsigned char> pixels;

	bool operator==(const Drawing &other) const {
		return kind == other.kind && coordinates == other.coordinates &&
			colours == other.colours && pixels == other.pixels;
	}
};

template <typename R>
std::vector<double> Coordinates(R rect) {
	return {rect.left, rect.top, rect.right, rect.bottom};
}

template <typename Types>
class RecordingSurface final : public Types::Surface {
	using Surface = typename Types::Surface;
	using Rectangle = typename Types::Rectangle;
	using Point = typename Types::Point;
	using Font = typename Types::Font;
	using Stroke = typename Types::Stroke;
	using Fill = typename Types::Fill;
	using FillStroke = typename Types::FillStroke;
	using Colour = typename Types::Colour;
	using ColourStop = typename Types::ColourStop;
	using ScreenLine = typename Types::ScreenLine;
	using ScreenLineLayout = typename Types::ScreenLineLayout;
	using GradientOptions = typename Surface::GradientOptions;
	using Ends = typename Surface::Ends;

public:
	std::vector<Drawing> drawn;
	bool throwOnFill = false;
	int divisions = 1;

	void Init(void *) override {}
	void Init(void *, void *) override {}
	std::unique_ptr<Surface> AllocatePixMap(int, int) override { return {}; }
	void SetMode(typename Types::SurfaceMode) override {}
	void Release() noexcept override {}
	int SupportsFeature(typename Types::Support) noexcept override { return 0; }
	bool Initialised() override { return true; }
	int LogPixelsY() override { return 96; }
	int PixelDivisions() override { return divisions; }
	int DeviceHeightFont(int points) override { return points; }
	void LineDraw(Point start, Point end, Stroke stroke) override {
		drawn.push_back({'l', {start.x, start.y, end.x, end.y, stroke.width}, {stroke.colour.AsInteger()}, {}});
	}
	void PolyLine(const Point *points, size_t count, Stroke stroke) override {
		DrawPath('n', points, count, {stroke.colour.AsInteger()}, stroke.width);
	}
	void Polygon(const Point *points, size_t count, FillStroke fill) override {
		DrawPath('p', points, count, {fill.fill.colour.AsInteger(), fill.stroke.colour.AsInteger()}, fill.stroke.width);
	}
	void DrawPath(char kind, const Point *points, size_t count, std::vector<int> colours, double width) {
		Drawing shape{kind, {width}, std::move(colours), {}};
		for (size_t i = 0; i < count; ++i) {
			shape.coordinates.push_back(points[i].x);
			shape.coordinates.push_back(points[i].y);
		}
		drawn.push_back(std::move(shape));
	}
		void RectangleDraw(Rectangle rect, FillStroke fill) override { Shape('r', rect, fill); }
	void RectangleFrame(Rectangle rect, Stroke stroke) override {
		Drawing frame{'r', Coordinates(rect), {stroke.colour.AsInteger()}, {}};
		frame.coordinates.push_back(stroke.width);
		drawn.push_back(std::move(frame));
	}
	void FillRectangle(Rectangle rect, Fill fill) override {
		if (throwOnFill)
			throw std::runtime_error("injected fold marker fill failure");
		drawn.push_back({'f', Coordinates(rect), {fill.colour.AsInteger()}, {}});
	}
	void FillRectangleAligned(Rectangle, Fill) override {}
	void FillRectangle(Rectangle, Surface &) override {}
	void RoundedRectangle(Rectangle, FillStroke) override {}
	void AlphaRectangle(Rectangle rect, double radius, FillStroke fill) override {
		Drawing shape{'a', Coordinates(rect), {fill.fill.colour.AsInteger(), fill.stroke.colour.AsInteger()}, {}};
		shape.coordinates.push_back(radius);
		shape.coordinates.push_back(fill.stroke.width);
		drawn.push_back(std::move(shape));
	}
	void GradientRectangle(Rectangle rect, const std::vector<ColourStop> &stops, GradientOptions options) override {
		Drawing gradient{'g', Coordinates(rect), {static_cast<int>(options)}, {}};
		for (const ColourStop &stop : stops) {
			gradient.coordinates.push_back(stop.position);
			gradient.colours.push_back(stop.colour.AsInteger());
		}
		drawn.push_back(std::move(gradient));
	}
	void DrawRGBAImage(Rectangle rect, int width, int height, const unsigned char *pixels) override {
		Drawing image{'i', Coordinates(rect), {width, height}, {}};
		const auto size = static_cast<size_t>(width) * height * 4;
		if (size)
			image.pixels.assign(pixels, pixels + size);
		drawn.push_back(std::move(image));
	}
		void Ellipse(Rectangle rect, FillStroke fill) override { Shape('e', rect, fill); }
	void Shape(char kind, Rectangle rect, FillStroke fill) {
		Drawing shape{kind, Coordinates(rect), {fill.fill.colour.AsInteger(), fill.stroke.colour.AsInteger()}, {}};
		shape.coordinates.push_back(fill.stroke.width);
		drawn.push_back(std::move(shape));
	}
	void Stadium(Rectangle, FillStroke, Ends) override {}
	void Copy(Rectangle, Point, Surface &) override {}
	std::unique_ptr<ScreenLineLayout> Layout(const ScreenLine *) override { return {}; }
	void DrawTextNoClip(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextClipped(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextTransparent(Rectangle, const Font *, double, std::string_view, Colour) override {}
	void MeasureWidths(const Font *, std::string_view, double *) override {}
	double WidthText(const Font *, std::string_view) override { return 0; }
	void DrawTextNoClipUTF8(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextClippedUTF8(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextTransparentUTF8(Rectangle, const Font *, double, std::string_view, Colour) override {}
	void MeasureWidthsUTF8(const Font *, std::string_view, double *) override {}
	double WidthTextUTF8(const Font *, std::string_view) override { return 0; }
	double Ascent(const Font *) override { return 10.75; }
	double Descent(const Font *) override { return 4.5; }
	double InternalLeading(const Font *) override { return 2.25; }
	double Height(const Font *) override { return 15.5; }
	double AverageCharWidth(const Font *) override { return 5.25; }
	void SetClip(Rectangle rect) override { drawn.push_back({'c', Coordinates(rect), {}, {}}); }
	void PopClip() override { drawn.push_back({'e', {}, {}, {}}); }
	void FlushCachedState() override {}
	void FlushDrawing() override {}
};

bool Compare() {
	Port::LineMarker port;
	Original::LineMarker original;
	RecordingSurface<PortTypes> portSurface;
	RecordingSurface<OriginalTypes> originalSurface;
	uint32_t random = 0x45bdf9d3;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 250; ++sample) {
		const double left = static_cast<int>(next() % 83) / 4.0 - 11;
		const double top = static_cast<int>(next() % 53) / 4.0 - 7;
		const double width = (next() % 160) / 4.0;
		const double height = (next() % 130) / 4.0;
		const Port::PRectangle area(left, top, left + width, top + height);
		const Original::PRectangle before(left, top, left + width, top + height);
		port.strokeWidth = original.strokeWidth = (static_cast<int>(next() % 1201) - 100) / 100.0;
		portSurface.divisions = originalSurface.divisions = 1 + static_cast<int>(next() % 3);
		const int fill = static_cast<int>(next() | 0xff000000);
		const int back = static_cast<int>(next() | 0xff000000);
		const int selected = static_cast<int>(next() | 0xff000000);
		port.fore = Port::ColourRGBA(fill);
		port.back = Port::ColourRGBA(back);
		port.backSelected = Port::ColourRGBA(selected);
		original.fore = Original::ColourRGBA(fill);
		original.back = Original::ColourRGBA(back);
		original.backSelected = Original::ColourRGBA(selected);
		for (int style = 8; style <= 22; ++style) {
			port.markType = static_cast<Scintilla::MarkerSymbol>(style);
			original.markType = static_cast<NotexReferenceScintilla::MarkerSymbol>(style);
			for (int part = 0; part <= 5; ++part) {
				port.DrawFoldingMark(&portSurface, area, static_cast<Port::LineMarker::FoldPart>(part));
				original.DrawFoldingMark(&originalSurface, before, static_cast<Original::LineMarker::FoldPart>(part));
				if (portSurface.drawn != originalSurface.drawn) {
					std::fprintf(stderr, "Fold marker sample %d, style %d, part %d\n", sample, style, part);
					return false;
				}
				portSurface.drawn.clear();
				originalSurface.drawn.clear();
			}
		}
	}
	port.markType = Scintilla::MarkerSymbol::VLine;
	original.markType = NotexReferenceScintilla::MarkerSymbol::VLine;
	portSurface.throwOnFill = originalSurface.throwOnFill = true;
	const auto fillFailureCaught = [](auto &marker, auto &surface, auto rect, auto part) {
		try {
			marker.DrawFoldingMark(&surface, rect, part);
		} catch (const std::runtime_error &) {
			return true;
		}
		return false;
	};
	return fillFailureCaught(port, portSurface, Port::PRectangle(0, 0, 14, 20), Port::LineMarker::FoldPart::body) &&
		fillFailureCaught(original, originalSurface, Original::PRectangle(0, 0, 14, 20), Original::LineMarker::FoldPart::body);
}

}

extern "C" bool notex_compare_fold_marker_reference() noexcept {
	try {
		return Compare();
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Fold marker reference: %s\n", error.what());
		return false;
	}
}

