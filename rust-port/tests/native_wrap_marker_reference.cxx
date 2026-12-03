// Compare original and migrated default wrap marker strokes at the Surface boundary.

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <iterator>

namespace NotexWrapMarkerReference {

using XYPOSITION = double;
enum class Supports { LineDrawsFinal };
struct Point {
	double x = 0;
	double y = 0;
	constexpr explicit Point(double x_ = 0, double y_ = 0) : x(x_), y(y_) {}
};
struct PRectangle {
	double left;
	double top;
	double right;
	double bottom;
	double Width() const noexcept { return right - left; }
	double Height() const noexcept { return bottom - top; }
};

PRectangle PixelAlignOutside(const PRectangle &rect, int divisions) noexcept {
	return {std::floor(rect.left * divisions) / divisions, std::floor(rect.top * divisions) / divisions,
		std::ceil(rect.right * divisions) / divisions, std::floor(rect.bottom * divisions) / divisions};
}

using ColourRGBA = uint32_t;
struct Stroke {
	ColourRGBA colour;
	double width;
	Stroke(ColourRGBA colour_, double width_) : colour(colour_), width(width_) {}
};

struct Surface {
	int divisions;
	bool finalPixel;
	unsigned int order = 0;
	size_t lines = 0;
	std::array<Stroke, 2> strokes{Stroke(0, 0), Stroke(0, 0)};
	std::array<size_t, 2> lengths{};
	Point points[7];
	Surface(int divisions_, bool finalPixel_) : divisions(divisions_), finalPixel(finalPixel_) {}
	bool SupportsFeature(Supports) noexcept {
		order = order * 10 + 1;
		return finalPixel;
	}
	int PixelDivisions() noexcept {
		order = order * 10 + 2;
		return divisions;
	}
	void PolyLine(const Point *shape, size_t count, Stroke stroke) noexcept {
		order = order * 10 + 3;
		if (lines < lengths.size()) {
			strokes[lines] = stroke;
			lengths[lines] = count;
			const size_t offset = lines ? lengths[0] : 0;
			for (size_t index = 0; index < count && index + offset < std::size(points); ++index)
				points[index + offset] = shape[index];
		}
		++lines;
	}
};

namespace Original {
#include "notex_reference_wrap_marker.inc"
}

namespace Ported {
#include "notex_wrap_marker_adapter.inc"
}

bool Same(double first, double second) noexcept {
	return first == second && std::signbit(first) == std::signbit(second);
}

bool Compare() {
	uint32_t random = 0x4ea0698f;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 2048; ++sample) {
		const double left = static_cast<int>(next() % 1024) / 16.0 - 32;
		const double top = static_cast<int>(next() % 1024) / 16.0 - 32;
		const double right = left + static_cast<int>(next() % 512) / 8.0 - 5;
		const double bottom = top + static_cast<int>(next() % 512) / 8.0 - 5;
		const PRectangle rectangle{left, top, right, bottom};
		const ColourRGBA colour = next();
		for (const int divisions : {1, 2, 3, 4}) {
			for (const bool final : {false, true}) {
				for (const bool end : {false, true}) {
					Surface expected{divisions, final};
					Surface actual{divisions, final};
					Original::DrawWrapMarker(&expected, rectangle, end, colour);
					Ported::DrawWrapMarker(&actual, rectangle, end, colour);
					bool equal = expected.order == actual.order && expected.lines == actual.lines && expected.lengths == actual.lengths;
					for (size_t stroke = 0; stroke < expected.strokes.size(); ++stroke)
						equal &= expected.strokes[stroke].colour == actual.strokes[stroke].colour &&
							Same(expected.strokes[stroke].width, actual.strokes[stroke].width);
					for (size_t point = 0; point < std::size(expected.points); ++point)
						equal &= Same(expected.points[point].x, actual.points[point].x) && Same(expected.points[point].y, actual.points[point].y);
					if (!equal) {
						std::fprintf(stderr, "Wrap marker differed on sample=%d divisions=%d final=%d end=%d\n", sample, divisions, final, end);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_wrap_marker_reference() {
	return NotexWrapMarkerReference::Compare();
}
