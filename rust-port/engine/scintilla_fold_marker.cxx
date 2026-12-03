// Scintilla Surface ABI for Rust fold marker geometry.
// Copyright 1998-2011 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "XPM.h"
#include "LineMarker.h"
#include "scintilla_ffi_exceptions.h"

namespace Scintilla::Internal {
namespace {

static_assert(std::is_standard_layout_v<Point> && sizeof(Point) == sizeof(double) * 2);
static_assert(std::is_standard_layout_v<PRectangle> && sizeof(PRectangle) == sizeof(double) * 4);

struct FoldMarkerRequest {
	PRectangle area;
	double stroke;
	int symbol;
	int part;
	int divisions;
	uint32_t foreground;
	uint32_t background;
	uint32_t selected;
};

struct FoldMarkerOperations {
	bool (*setClip)(void *, const PRectangle *) noexcept;
	bool (*popClip)(void *) noexcept;
	bool (*shape)(void *, const PRectangle *, uint32_t, uint32_t, double, bool) noexcept;
	bool (*fill)(void *, const PRectangle *, uint32_t) noexcept;
	bool (*tail)(void *, const Point *, uint32_t, double) noexcept;
};

extern "C" void notex_fold_marker_draw(const FoldMarkerRequest *request, void *context,
	const FoldMarkerOperations *ops) noexcept;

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

constexpr FoldMarkerOperations operations{
	[](void *state, const PRectangle *rect) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.SetClip(*rect); });
	},
	[](void *state) noexcept {
		return DrawOnSurface(state, [](Surface &surface) { surface.PopClip(); });
	},
	[](void *state, const PRectangle *rect, uint32_t fill, uint32_t frame, double width, bool circle) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) {
			const FillStroke style(Colour(fill), Colour(frame), width);
			if (circle)
				surface.Ellipse(*rect, style);
			else
				surface.RectangleDraw(*rect, style);
		});
	},
	[](void *state, const PRectangle *rect, uint32_t colour) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.FillRectangle(*rect, Colour(colour)); });
	},
	[](void *state, const Point *points, uint32_t colour, double width) noexcept {
		return DrawOnSurface(state, [&](Surface &surface) { surface.PolyLine(points, 3, Stroke(Colour(colour), width)); });
	},
};

}

void LineMarker::DrawFoldingMark(Surface *surface, const PRectangle &area, FoldPart part) const {
	const FoldMarkerRequest request{
		area, strokeWidth, static_cast<int>(markType), static_cast<int>(part), surface->PixelDivisions(),
		static_cast<uint32_t>(fore.AsInteger()), static_cast<uint32_t>(back.AsInteger()),
		static_cast<uint32_t>(backSelected.AsInteger()),
	};
	Painter painter{surface, {}};
	notex_fold_marker_draw(&request, &painter, &operations);
	if (painter.failure)
		std::rethrow_exception(painter.failure);
}

}
