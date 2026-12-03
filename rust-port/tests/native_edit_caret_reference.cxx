// Compare actual C++ caret placement adapters with the vendored geometry.

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <limits>

#include "CharacterType.h"

namespace NotexEditCaretReference {

using Scintilla::Internal::IsControl;
using XYPOSITION = double;

#include "notex_edit_caret_declarations.inc"

struct ViewStyle {
	enum class CaretShape { invisible, line, block, bar };
	struct { int width; } caret;
	double aveCharWidth;
	CaretShape shape;
	CaretShape CaretShapeForMode(bool, bool) const noexcept { return shape; }
};

struct Rectangle {
	double left;
	double top;
	double right;
	double bottom;
};

struct Geometry {
	Rectangle rect;
	bool invert;
};

template <bool ported>
Geometry Place(double xposCaret, int xOrigin, Rectangle rcCaret, double widthOverstrikeCaret,
	ViewStyle vsDraw, char character, int mode) {
	const bool drawDrag = mode & 1;
	const bool drawOverstrikeCaret = mode & 2;
	const bool imeCaretBlockOverride = mode & 4;
	const bool canDrawBlockCaret = mode & 8;
	const bool mainCaret = mode & 16;
	const struct { bool inOverstrike; } model{drawOverstrikeCaret};
	const struct { char chars[1]; } line{{character}};
	const auto *ll = &line;
	const int offset = 0;
	bool drawBlockCaret = false;
	if constexpr (ported) {
#include "notex_edit_caret_adapter.inc"
	} else {
#include "notex_reference_edit_caret.inc"
	}
	return {rcCaret, drawBlockCaret};
}

bool Same(double first, double second) noexcept {
	return (first == second && std::signbit(first) == std::signbit(second)) || (std::isnan(first) && std::isnan(second));
}

bool Compare() {
	constexpr double interesting[] = {-0.0, 0.0, 0.499, 0.5, 0.5100001, 1.0, 1.01, 1.5, 2.5, 3.0, 4.0,
		-1.5, -0.5, std::numeric_limits<double>::infinity(), std::numeric_limits<double>::quiet_NaN()};
	uint32_t random = 0x4fdc2512;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 256; ++sample) {
		const double x = sample < 32 ? interesting[sample % 15] : static_cast<int>(next() % 2048) / 16.0 - 32;
		const int origin = static_cast<int>(next() % 121) - 40;
		const double measured = sample < 64 ? interesting[(sample * 3 + 1) % 15] : static_cast<int>(next() % 256) / 8.0;
		const double average = sample < 64 ? interesting[(sample * 7 + 2) % 15] : static_cast<int>(next() % 256) / 8.0;
		const int width = static_cast<int>(next() % 21);
		const char character = sample % 3 == 0 ? '\t' : sample % 3 == 1 ? '\x7f' : 'X';
		const Rectangle rectangle{0, static_cast<double>(sample), 100, static_cast<double>(sample + 17)};
		for (int shape = 0; shape < 4; ++shape) {
			const ViewStyle style{{width}, average, static_cast<ViewStyle::CaretShape>(shape)};
			for (int mode = 0; mode < 32; ++mode) {
				const auto expected = Place<false>(x, origin, rectangle, measured, style, character, mode);
				const auto actual = Place<true>(x, origin, rectangle, measured, style, character, mode);
				if (expected.invert != actual.invert || !Same(expected.rect.left, actual.rect.left) ||
					!Same(expected.rect.right, actual.rect.right) || !Same(expected.rect.top, actual.rect.top) ||
					!Same(expected.rect.bottom, actual.rect.bottom)) {
					std::fprintf(stderr, "Caret placement differed on sample=%d shape=%d mode=%d\n", sample, shape, mode);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_edit_caret_reference() {
	return NotexEditCaretReference::Compare();
}
