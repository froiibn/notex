// Scintilla Surface ABI for the Rust indicator renderer.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Indicator.h"
#include "scintilla_ffi_exceptions.h"

namespace Scintilla::Internal {
namespace {

static_assert(std::is_standard_layout_v<Point> && sizeof(Point) == sizeof(double) * 2);
static_assert(std::is_standard_layout_v<PRectangle> && sizeof(PRectangle) == sizeof(double) * 4);

struct IndicatorRequest {
	PRectangle range;
	PRectangle line;
	PRectangle character;
	double strokeWidth;
	int normalStyle;
	uint32_t normalColour;
	int hoverStyle;
	uint32_t hoverColour;
	uint32_t value;
	uint32_t fillAlpha;
	uint32_t outlineAlpha;
	int divisions;
	bool valueForeground;
	bool hovered;
};

struct IndicatorColourStop {
	double position;
	uint32_t colour;
};

struct IndicatorOperations {
	bool (*setClip)(void *, const PRectangle *) noexcept;
	bool (*popClip)(void *) noexcept;
	bool (*fill)(void *, const PRectangle *, uint32_t) noexcept;
	bool (*frame)(void *, const PRectangle *, uint32_t, double) noexcept;
	bool (*alphaRect)(void *, const PRectangle *, double, uint32_t, uint32_t, double) noexcept;
	bool (*line)(void *, const Point *, const Point *, uint32_t, double) noexcept;
	bool (*path)(void *, const Point *, size_t, uint32_t, double, bool) noexcept;
	bool (*image)(void *, const PRectangle *, int, int, const unsigned char *) noexcept;
	bool (*gradient)(void *, const PRectangle *, const IndicatorColourStop *, size_t) noexcept;
};

extern "C" void notex_indicator_draw(const IndicatorRequest *request, void *context,
	const IndicatorOperations *ops) noexcept;

struct Painter {
	Surface *surface;
	std::exception_ptr failure;
};

template <typename Action>
bool DrawOnSurface(void *state, Action action) noexcept {
	auto &painter = *static_cast<Painter *>(state);
	return GuardEngineCallback(painter.failure, false, [&] {
		action(*painter.surface);
		return true;
	});
}

ColourRGBA Colour(uint32_t value) noexcept { return ColourRGBA(static_cast<int>(value)); }

constexpr IndicatorOperations operations{
	[](void *state, const PRectangle *rect) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.SetClip(*rect); });
	},
	[](void *state) noexcept {
		return DrawOnSurface(state, [](Surface &surface) { surface.PopClip(); });
	},
	[](void *state, const PRectangle *rect, uint32_t colour) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.FillRectangle(*rect, Colour(colour)); });
	},
	[](void *state, const PRectangle *rect, uint32_t colour, double width) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.RectangleFrame(*rect, Stroke(Colour(colour), width)); });
	},
	[](void *state, const PRectangle *rect, double corner, uint32_t fill, uint32_t outline, double width) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) {
			surface.AlphaRectangle(*rect, corner, FillStroke(Colour(fill), Colour(outline), width));
		});
	},
	[](void *state, const Point *start, const Point *end, uint32_t colour, double width) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.LineDraw(*start, *end, Stroke(Colour(colour), width)); });
	},
	[](void *state, const Point *points, size_t size, uint32_t colour, double width, bool fill) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) {
			if (fill)
				surface.Polygon(points, size, FillStroke(Colour(colour)));
			else
				surface.PolyLine(points, size, Stroke(Colour(colour), width));
		});
	},
	[](void *state, const PRectangle *rect, int width, int height, const unsigned char *pixels) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.DrawRGBAImage(*rect, width, height, pixels); });
	},
	[](void *state, const PRectangle *rect, const IndicatorColourStop *stops, size_t size) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) {
			std::vector<ColourStop> colours;
			colours.reserve(size);
			for (size_t index = 0; index < size; ++index)
				colours.emplace_back(stops[index].position, Colour(stops[index].colour));
			surface.GradientRectangle(*rect, colours, Surface::GradientOptions::topToBottom);
		});
	},
};

}

void Indicator::Draw(Surface *surface, const PRectangle &range, const PRectangle &line,
	const PRectangle &character, State state, int value) const {
	const IndicatorRequest request{
		range, line, character, strokeWidth, static_cast<int>(sacNormal.style),
		static_cast<uint32_t>(sacNormal.fore.AsInteger()), static_cast<int>(sacHover.style),
		static_cast<uint32_t>(sacHover.fore.AsInteger()), static_cast<uint32_t>(value),
		static_cast<uint32_t>(fillAlpha), static_cast<uint32_t>(outlineAlpha), surface->PixelDivisions(),
		FlagSet(Flags(), IndicFlag::ValueFore), state == State::hover,
	};
	Painter painter{surface, {}};
	notex_indicator_draw(&request, &painter, &operations);
	if (painter.failure)
		std::rethrow_exception(painter.failure);
}

bool Indicator::SetStyle(IndicatorStyle style) noexcept {
	const bool different = (sacNormal.style != style) || (sacHover.style != style);
	sacNormal.style = style;
	sacHover.style = style;
	return different;
}

bool Indicator::SetFore(ColourRGBA fore) noexcept {
	const bool different = (sacNormal.fore != fore) || (sacHover.fore != fore);
	sacNormal.fore = fore;
	sacHover.fore = fore;
	return different;
}

}
