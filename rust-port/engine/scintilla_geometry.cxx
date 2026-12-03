// Preserves Scintilla's C++ value ABI for Rust geometry calculations.
// Copyright 2020 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstdint>

#include "Geometry.h"

struct GeometryRectangle {
	double left;
	double top;
	double right;
	double bottom;
};

struct GeometryInterval {
	double left;
	double right;
};

extern "C" {
GeometryRectangle notex_geometry_clamp(GeometryRectangle rect, int edge, double position) noexcept;
GeometryRectangle notex_geometry_side(GeometryRectangle rect, int edge, double size) noexcept;
GeometryInterval notex_geometry_intersection(GeometryInterval a, GeometryInterval b) noexcept;
double notex_geometry_align(double position, int divisions) noexcept;
double notex_geometry_floor(double position, int divisions) noexcept;
double notex_geometry_ceil(double position, int divisions) noexcept;
GeometryRectangle notex_geometry_align_rect(GeometryRectangle rect, int divisions, bool outside) noexcept;
uint32_t notex_geometry_mix(uint32_t a, uint32_t b) noexcept;
uint32_t notex_geometry_mix_proportion(uint32_t a, uint32_t b, double proportion) noexcept;
}

namespace Scintilla::Internal {

namespace {

static_assert(static_cast<int>(Edge::left) == 0 && static_cast<int>(Edge::top) == 1 &&
	static_cast<int>(Edge::bottom) == 2 && static_cast<int>(Edge::right) == 3);

GeometryRectangle Native(PRectangle rect) noexcept {
	return {rect.left, rect.top, rect.right, rect.bottom};
}

PRectangle ScintillaRect(GeometryRectangle rect) noexcept {
	return PRectangle(rect.left, rect.top, rect.right, rect.bottom);
}

}

PRectangle Clamp(PRectangle rect, Edge edge, XYPOSITION position) noexcept {
	return ScintillaRect(notex_geometry_clamp(Native(rect), static_cast<int>(edge), position));
}

PRectangle Side(PRectangle rect, Edge edge, XYPOSITION size) noexcept {
	return ScintillaRect(notex_geometry_side(Native(rect), static_cast<int>(edge), size));
}

Interval Intersection(Interval a, Interval b) noexcept {
	const auto overlap = notex_geometry_intersection({a.left, a.right}, {b.left, b.right});
	return {overlap.left, overlap.right};
}

PRectangle Intersection(PRectangle rect, Interval horizontalBounds) noexcept {
	const Interval overlap = Intersection(HorizontalBounds(rect), horizontalBounds);
	return PRectangle(overlap.left, rect.top, overlap.right, rect.bottom);
}

Interval HorizontalBounds(PRectangle rect) noexcept {
	return {rect.left, rect.right};
}

XYPOSITION PixelAlign(XYPOSITION position, int divisions) noexcept {
	return notex_geometry_align(position, divisions);
}

XYPOSITION PixelAlignFloor(XYPOSITION position, int divisions) noexcept {
	return notex_geometry_floor(position, divisions);
}

XYPOSITION PixelAlignCeil(XYPOSITION position, int divisions) noexcept {
	return notex_geometry_ceil(position, divisions);
}

Point PixelAlign(const Point &point, int divisions) noexcept {
	return Point(PixelAlign(point.x, divisions), PixelAlign(point.y, divisions));
}

PRectangle PixelAlign(const PRectangle &rect, int divisions) noexcept {
	return ScintillaRect(notex_geometry_align_rect(Native(rect), divisions, false));
}

PRectangle PixelAlignOutside(const PRectangle &rect, int divisions) noexcept {
	return ScintillaRect(notex_geometry_align_rect(Native(rect), divisions, true));
}

ColourRGBA ColourRGBA::MixedWith(ColourRGBA other) const noexcept {
	return ColourRGBA(static_cast<int>(notex_geometry_mix(AsInteger(), other.AsInteger())));
}

ColourRGBA ColourRGBA::MixedWith(ColourRGBA other, double proportion) const noexcept {
	return ColourRGBA(static_cast<int>(notex_geometry_mix_proportion(AsInteger(), other.AsInteger(), proportion)));
}

}
