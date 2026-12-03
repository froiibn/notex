// Compare Scintilla's original and migrated EOL badge and text rectangles.

#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <string_view>

#include "Position.h"
#include "ScintillaTypes.h"

namespace NotexEolBadgeReference {

using Scintilla::EOLAnnotationVisible;
using XYPOSITION = double;
constexpr size_t StyleFoldDisplayText = 0;

struct PRectangle {
	double left;
	double top;
	double right;
	double bottom;
	constexpr PRectangle(double left_, double top_, double right_, double bottom_) :
		left(left_), top(top_), right(right_), bottom(bottom_) {}
	double Height() const noexcept { return bottom - top; }
};

struct Font {};
struct FontReference { const Font *get() const noexcept { return nullptr; } };

struct Surface {
	enum class Ends { semiCircles = 0, leftFlat = 1, leftAngle = 2, rightFlat = 16, rightAngle = 32 };
	double annotation;
	double fold;
	int measureOrder = 0;
	double WidthTextUTF8(const Font *, std::string_view) noexcept {
		measureOrder = measureOrder * 10 + 1;
		return annotation;
	}
	double WidthText(const Font *, std::string_view) noexcept {
		measureOrder = measureOrder * 10 + 2;
		return fold;
	}
};

struct ViewStyle {
	EOLAnnotationVisible eolAnnotationVisible;
	double aveCharWidth;
	struct { double spaceWidth; FontReference font; } styles[1];
};
struct LineLayout {
	int numCharsInLine = 7;
	double end;
	int EndLineStyle() const noexcept { return 0; }
	double GetPosition(int) const noexcept { return end; }
};
struct Model {
	bool fold;
	Sci::Position virtualSpace;
	Sci::Position VirtualSpaceForLine(Sci::Line) const noexcept { return virtualSpace; }
	const char *GetFoldDisplayText(Sci::Line) const noexcept { return fold ? "fold" : nullptr; }
};

struct Badge {
	Surface::Ends ends;
	PRectangle segment;
	PRectangle text;
};

#include "notex_reference_eol_badge_padding.inc"
#include "notex_eol_badge_declarations.inc"

template <bool ported>
Badge Place(Surface *surface, const ViewStyle &vsDraw, const LineLayout *ll, Model model,
	PRectangle rcLine, int xStart, double subLineStart) {
	PRectangle rcSegment = rcLine;
	const Font *fontText = nullptr;
	const std::string_view eolAnnotationText = "annotation";
	constexpr Sci::Line line = 3;
	if constexpr (ported) {
#include "notex_eol_badge_adapter.inc"
		return {ends, rcSegment, rcText};
	} else {
#include "notex_reference_eol_badge_layout.inc"
		return {ends, rcSegment, rcText};
	}
}

bool Same(double a, double b) noexcept {
	return a == b && std::signbit(a) == std::signbit(b);
}

bool Same(const PRectangle &a, const PRectangle &b) noexcept {
	return Same(a.left, b.left) && Same(a.top, b.top) && Same(a.right, b.right) && Same(a.bottom, b.bottom);
}

bool Compare() {
	constexpr int modes[] = {0, 1, 2, 3, 15, 16, 32, 255, 256, 257, 258, 272, 273, 274, 288, 289, 290,
		511, 0x22a, 0x1000, 0x1001, -1, -2, -256};
	uint32_t random = 0x4718fe29;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 768; ++sample) {
		const double top = static_cast<int>(next() % 512) / 16.0 - 8.0;
		const double height = static_cast<int>(next() % 512) / 16.0 - 3.0;
		const PRectangle rect{0, top, 640, top + height};
		const int x = static_cast<int>(next() % 241) - 30;
		const LineLayout line{7, static_cast<int>(next() % 1048576) / 32.0};
		const double subStart = static_cast<int>(next() % 16384) / 16.0;
		const double annotationWidth = static_cast<int>(next() % 8192) / 32.0;
		const double foldWidth = static_cast<int>(next() % 8192) / 32.0;
		const double average = static_cast<int>(next() % 512) / 32.0;
		const double spaceWidth = static_cast<int>(next() % 512) / 32.0;
		const Sci::Position virtualSpace = next() % 64;
		for (const int mode : modes) {
			const ViewStyle view{static_cast<EOLAnnotationVisible>(mode), average, {{spaceWidth, {}}}};
			for (const bool fold : {false, true}) {
				Surface original{annotationWidth, foldWidth};
				Surface migrated{annotationWidth, foldWidth};
				const auto expected = Place<false>(&original, view, &line, {fold, virtualSpace}, rect, x, subStart);
				const auto actual = Place<true>(&migrated, view, &line, {fold, virtualSpace}, rect, x, subStart);
				if (expected.ends != actual.ends || !Same(expected.segment, actual.segment) ||
					!Same(expected.text, actual.text) || original.measureOrder != migrated.measureOrder) {
					std::fprintf(stderr, "EOL badge differed on sample=%d mode=%d fold=%d\n", sample, mode, fold);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_eol_badge_reference() {
	return NotexEolBadgeReference::Compare();
}
