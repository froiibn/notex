// Compare Rust indicator surface commands and pixels with the original.

#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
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
#include "Indicator.h"
#undef SCINTILLATYPES_H
#undef GEOMETRY_H
#undef PLATFORM_H
#undef PLAT_WIN
#undef INDICATOR_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/Geometry.h"
#include "Platform.h"
#include "../../scintilla/src/Indicator.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

#define INDICATOR_TYPES(Name, Engine, Style) \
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

INDICATOR_TYPES(PortTypes, Port, Scintilla);
INDICATOR_TYPES(OriginalTypes, Original, NotexReferenceScintilla);
#undef INDICATOR_TYPES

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
	void RectangleDraw(Rectangle, FillStroke) override {}
	void RectangleFrame(Rectangle rect, Stroke stroke) override {
		Drawing frame{'r', Coordinates(rect), {stroke.colour.AsInteger()}, {}};
		frame.coordinates.push_back(stroke.width);
		drawn.push_back(std::move(frame));
	}
	void FillRectangle(Rectangle rect, Fill fill) override {
		if (throwOnFill)
			throw std::runtime_error("injected indicator fill failure");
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
	void Ellipse(Rectangle, FillStroke) override {}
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
	RecordingSurface<PortTypes> portSurface;
	RecordingSurface<OriginalTypes> originalSurface;
	Port::Indicator port;
	Original::Indicator original;
	uint32_t random = 0x35f13c90;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 300; ++sample) {
		const double left = static_cast<int>(next() % 80) / 4.0 - 10;
		const double top = static_cast<int>(next() % 40) / 4.0 - 5;
		const double width = sample == 0 ? 4'050.0 : 2.0 + (next() % 120) / 4.0;
		const double height = 2.0 + (next() % 25) / 4.0;
		const double characterWidth = (next() % 11) / 4.0;
		const Port::PRectangle range(left, top, left + width, top + height);
		const Port::PRectangle line(left - 1, top - 4, left + width + 3, top + height + 2);
		const Port::PRectangle character(left + 1, top, left + 1 + characterWidth, top + height);
		const auto toOriginal = [](Port::PRectangle rect) {
			return Original::PRectangle(rect.left, rect.top, rect.right, rect.bottom);
		};
		port.strokeWidth = original.strokeWidth = 0.5 + static_cast<double>(next() % 951) / 100;
		port.fillAlpha = original.fillAlpha = static_cast<int>(next() % 256);
		port.outlineAlpha = original.outlineAlpha = static_cast<int>(next() % 256);
		portSurface.divisions = originalSurface.divisions = 1 + static_cast<int>(next() % 3);
		const int colour = static_cast<int>(next() | 0xff000000);
		const int hoverColour = static_cast<int>(next() | 0xff000000);
		const int value = static_cast<int>(next() | 0x01000000);
		const bool useValue = next() % 2 != 0;
		port.attributes = static_cast<Scintilla::IndicFlag>(useValue);
		original.attributes = static_cast<NotexReferenceScintilla::IndicFlag>(useValue);
		for (int style = 0; style <= 24; ++style) {
			const int hoverStyle = (style + 17) % 25;
			if (port.SetStyle(static_cast<Scintilla::IndicatorStyle>(style)) !=
				original.SetStyle(static_cast<NotexReferenceScintilla::IndicatorStyle>(style)))
				return false;
			if (port.SetFore(Port::ColourRGBA(colour)) != original.SetFore(Original::ColourRGBA(colour)))
				return false;
			port.sacHover = {static_cast<Scintilla::IndicatorStyle>(hoverStyle), Port::ColourRGBA(hoverColour)};
			original.sacHover = {static_cast<NotexReferenceScintilla::IndicatorStyle>(hoverStyle), Original::ColourRGBA(hoverColour)};
			for (bool hovered : {false, true}) {
				port.Draw(&portSurface, range, line, character, static_cast<Port::Indicator::State>(hovered), value);
				original.Draw(&originalSurface, toOriginal(range), toOriginal(line), toOriginal(character),
					static_cast<Original::Indicator::State>(hovered), value);
				if (portSurface.drawn != originalSurface.drawn) {
					std::fprintf(stderr, "Indicator sample %d, style %d, hovered %d\n", sample, style, hovered);
					return false;
				}
				portSurface.drawn.clear();
				originalSurface.drawn.clear();
			}
		}
	}
	port.SetStyle(Scintilla::IndicatorStyle::Dots);
	port.strokeWidth = 0;
	const Port::PRectangle one(0, 0, 1, 2);
	portSurface.divisions = 1;
	port.Draw(&portSurface, one, one, one, Port::Indicator::State::normal, 0);
	if (!portSurface.drawn.empty())
		return false;
	port.SetStyle(Scintilla::IndicatorStyle::DotBox);
	port.Draw(&portSurface, one, one, one, Port::Indicator::State::normal, 0);
	if (portSurface.drawn.size() != 1 || portSurface.drawn.front().pixels.size() != 4)
		return false;
	port.SetStyle(Scintilla::IndicatorStyle::Plain);
	original.SetStyle(NotexReferenceScintilla::IndicatorStyle::Plain);
	portSurface.throwOnFill = originalSurface.throwOnFill = true;
	const auto fillFailureCaught = [](auto &indicator, auto &surface, auto rect, auto state) {
		try {
			indicator.Draw(&surface, rect, rect, rect, state, 0);
		} catch (const std::runtime_error &) {
			return true;
		}
		return false;
	};
	const Original::PRectangle oldOne(0, 0, 1, 2);
	return fillFailureCaught(port, portSurface, one, Port::Indicator::State::normal) &&
		fillFailureCaught(original, originalSurface, oldOne, Original::Indicator::State::normal);
}

}

extern "C" bool notex_compare_indicator_reference() noexcept {
	try {
		return Compare();
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Indicator reference: %s\n", error.what());
		return false;
	}
}

