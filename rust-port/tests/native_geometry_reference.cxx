// Compare geometry, pixel alignment, and colour math with vendored Scintilla.

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <limits>

#include "Geometry.h"
#undef GEOMETRY_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/Geometry.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(double a, double b) {
	if (std::isnan(a) && std::isnan(b))
		return true;
	return std::memcmp(&a, &b, sizeof(a)) == 0;
}

bool Same(Port::Interval a, Original::Interval b) {
	return Same(a.left, b.left) && Same(a.right, b.right);
}

bool Same(Port::PRectangle a, Original::PRectangle b) {
	return Same(a.left, b.left) && Same(a.top, b.top) && Same(a.right, b.right) && Same(a.bottom, b.bottom);
}

bool Same(Port::Point a, Original::Point b) {
	return Same(a.x, b.x) && Same(a.y, b.y);
}

bool Coordinates(double x, double y, int divisions) {
	const Port::Point point(x, y);
	const Original::Point refPoint(x, y);
	const Port::PRectangle rect(x, y, x + 20.25, y + 30.75);
	const Original::PRectangle refRect(x, y, x + 20.25, y + 30.75);
	return Same(Port::PixelAlign(x, divisions), Original::PixelAlign(x, divisions)) &&
	       Same(Port::PixelAlignFloor(x, divisions), Original::PixelAlignFloor(x, divisions)) &&
	       Same(Port::PixelAlignCeil(x, divisions), Original::PixelAlignCeil(x, divisions)) &&
	       Same(Port::PixelAlign(point, divisions), Original::PixelAlign(refPoint, divisions)) &&
	       Same(Port::PixelAlign(rect, divisions), Original::PixelAlign(refRect, divisions)) &&
	       Same(Port::PixelAlignOutside(rect, divisions), Original::PixelAlignOutside(refRect, divisions));
}

bool Clipping(double x, double y, double cut) {
	const Port::PRectangle rect(x, y, x + 10.5, y + 10.5);
	const Original::PRectangle refRect(x, y, x + 10.5, y + 10.5);
	const Port::Interval bounds{cut - 1.5, cut + 9.5};
	const Original::Interval refBounds{cut - 1.5, cut + 9.5};
	if (!Same(Port::HorizontalBounds(rect), Original::HorizontalBounds(refRect)) ||
	    !Same(Port::Intersection(rect, bounds), Original::Intersection(refRect, refBounds)) ||
	    !Same(Port::Intersection(bounds, Port::HorizontalBounds(rect)),
		Original::Intersection(refBounds, Original::HorizontalBounds(refRect))))
		return false;
	for (const int edge : {-1, 0, 1, 2, 3, 4}) {
		const auto portEdge = static_cast<Port::Edge>(edge);
		const auto refEdge = static_cast<Original::Edge>(edge);
		if (!Same(Port::Clamp(rect, portEdge, cut), Original::Clamp(refRect, refEdge, cut)) ||
		    !Same(Port::Side(rect, portEdge, cut), Original::Side(refRect, refEdge, cut)))
			return false;
	}
	return true;
}

bool Colours(uint32_t a, uint32_t b, double proportion) {
	const Port::ColourRGBA colour(static_cast<int>(a));
	const Port::ColourRGBA other(static_cast<int>(b));
	const Original::ColourRGBA refColour(static_cast<int>(a));
	const Original::ColourRGBA refOther(static_cast<int>(b));
	return colour.MixedWith(other).AsInteger() == refColour.MixedWith(refOther).AsInteger() &&
	       colour.MixedWith(other, proportion).AsInteger() == refColour.MixedWith(refOther, proportion).AsInteger();
}

bool Run() {
	const double infinity = std::numeric_limits<double>::infinity();
	const double nan = std::numeric_limits<double>::quiet_NaN();
	const double tiny = std::numeric_limits<double>::denorm_min();
	const double coordinates[] = {0.0, -0.0, tiny, -tiny, 0.25, -0.25, 0.5, -0.5,
		0.75, -0.75, 2.5, -2.5, 0x1p52, -0x1p52, infinity, -infinity, nan};
	for (const int divisions : {-3, -1, 0, 1, 2, 3, 64}) {
		for (const double x : coordinates) {
			for (const double y : coordinates) {
				if (!Coordinates(x, y, divisions))
					return false;
			}
		}
	}
	for (const double cut : coordinates) {
		if (!Clipping(0.0, -0.0, cut) || !Clipping(-0.0, 0.0, cut))
			return false;
	}
	uint32_t random = 0x18cab65d;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random;
	};
	const auto position = [&]() {
		return (static_cast<double>(next()) - 0x1p31) / 10000.0;
	};
	for (int sample = 0; sample < 10000; ++sample) {
		const double x = position();
		const double y = position();
		const double cut = position();
		const auto a = next();
		const auto b = next();
		const double proportion = (next() % 10001) / 10000.0;
		if (!Coordinates(x, y, 1 + next() % 8) || !Clipping(x, y, cut) ||
		    !Colours(a, b, proportion) || !Colours(a, b, 0.5)) {
			std::fprintf(stderr, "Geometry or colour sample %d\n", sample);
			return false;
		}
	}
	return Colours(0x11223344, 0xaabbccdd, 0.0) && Colours(0x11223344, 0xaabbccdd, 1.0);
}

}

extern "C" bool notex_compare_geometry_reference() noexcept {
	return Run();
}
