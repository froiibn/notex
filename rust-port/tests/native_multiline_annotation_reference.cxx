// Compare original and migrated multiline annotation geometry and row bytes.

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <string>
#include <vector>

#include "Position.h"
#include "ScintillaTypes.h"

namespace NotexMultilineAnnotationReference {

using Scintilla::AnnotationVisible;
using Scintilla::FlagSet;
using XYPOSITION = double;
constexpr size_t StyleDefault = 0;
enum class DrawPhase { none = 0, back = 1 };

#include "notex_multiline_annotation_declarations.inc"

struct PRectangle {
	double left;
	double top;
	double right;
	double bottom;
	bool operator==(const PRectangle &other) const noexcept {
		return left == other.left && top == other.top && right == other.right && bottom == other.bottom;
	}
};

using Colour = uint32_t;
struct Fill { Colour colour; explicit Fill(Colour colour_) : colour(colour_) {} };

struct Surface {
	int measuredWidth;
	int measures = 0;
	int fills = 0;
	PRectangle filled{};
	Colour colour = 0;
	void FillRectangleAligned(PRectangle rect, Fill fill) noexcept {
		++fills;
		filled = rect;
		colour = fill.colour;
	}
};

struct ViewStyle {
	AnnotationVisible annotationVisible;
	int annotationStyleOffset = 5;
	double spaceWidth;
	struct Style { Colour back; };
	std::array<Style, 64> styles{};
	ViewStyle(AnnotationVisible mode, double space) : annotationVisible(mode), spaceWidth(space) {
		for (size_t index = 0; index < styles.size(); ++index)
			styles[index].back = static_cast<Colour>(index * 1111u);
	}
	bool ValidStyle(size_t index) const noexcept { return index < styles.size(); }
};

struct StyledText {
	const char *text;
	size_t length;
	bool multipleStyles;
	size_t style;
	const unsigned char *styles;
	size_t LineLength(size_t start) const noexcept {
		size_t cur = start;
		while (cur < length && text[cur] != '\n')
			++cur;
		return cur - start;
	}
	size_t StyleAt(size_t start) const noexcept {
		return multipleStyles && length ? styles[std::min(start, length - 1)] : style;
	}
};

struct Document {
	int rows;
	int AnnotationLines(Sci::Line) const noexcept { return rows; }
};
struct Model { bool trackLineWidth; const Document *pdoc; };

bool AnnotationBoxedOrIndented(AnnotationVisible visible) noexcept {
	return visible == AnnotationVisible::Boxed || visible == AnnotationVisible::Indented;
}

int WidestLineWidth(Surface *surface, const ViewStyle &, int, const StyledText &) noexcept {
	++surface->measures;
	return surface->measuredWidth;
}

struct Result {
	PRectangle segment;
	PRectangle text;
	size_t start;
	size_t length;
	bool top;
	bool bottom;
	bool operator==(const Result &other) const noexcept {
		return segment == other.segment && text == other.text && start == other.start && length == other.length &&
			top == other.top && bottom == other.bottom;
	}
};

struct Planner {
	int updates = 0;
	int updatedWidth = 0;
	void UpdateMaxWidth(int width) noexcept { ++updates; updatedWidth = width; }

	template <bool ported>
	Result Plan(Surface *surface, Model model, const ViewStyle &vsDraw, const StyledText &stAnnotation,
		PRectangle rcSegment, DrawPhase phase, int xOrigin, int indentation, int annotationLine) {
		const int indent = static_cast<int>(indentation * vsDraw.spaceWidth);
		constexpr Sci::Line line = 5;
		if constexpr (ported) {
#include "notex_multiline_annotation_adapter.inc"
			return {rcSegment, rcText, start, lengthAnnotation, layout.borderTop, layout.borderBottom};
		} else {
#include "notex_reference_multiline_annotation.inc"
			return {rcSegment, rcText, start, lengthAnnotation, annotationLine == 0, annotationLine == annotationLines - 1};
		}
	}
};

bool Compare() {
	uint32_t random = 0x45de2f81;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 512; ++sample) {
		std::string bytes;
		for (int index = 0; index < sample % 79; ++index)
			bytes += index % 7 ? static_cast<char>(next()) : '\n';
		if (sample % 3 == 0)
			bytes += '\n';
		std::vector<unsigned char> styles(bytes.size());
		for (auto &style : styles)
			style = static_cast<unsigned char>(next() % 32);
		const Document document{1 + static_cast<int>(std::count(bytes.begin(), bytes.end(), '\n'))};
		const StyledText text{bytes.data(), bytes.size(), (sample % 2 != 0) && !bytes.empty(), 3, styles.data()};
		const PRectangle rectangle{0, 0, 640, 23};
		const int origin = static_cast<int>(next() % 100) - 20;
		const int indentation = static_cast<int>(next() % 24);
		const int measured = static_cast<int>(next() % 600);
		const double space = static_cast<int>(next() % 96) / 8.0;
		for (int query = 0; query < 8; ++query) {
			const int row = query == 0 ? 0 : query == 1 ? document.rows - 1 : static_cast<int>(next() % document.rows);
			for (int mode = 0; mode < 16; ++mode) {
				const ViewStyle view(static_cast<AnnotationVisible>(mode & 3), space);
				const Model model{bool(mode & 4), &document};
				const DrawPhase phase = mode & 8 ? DrawPhase::back : DrawPhase::none;
				Planner original;
				Planner migrated;
				Surface expectedSurface{measured};
				Surface actualSurface{measured};
				const auto expected = original.Plan<false>(&expectedSurface, model, view, text, rectangle, phase,
					origin, indentation, row);
				const auto actual = migrated.Plan<true>(&actualSurface, model, view, text, rectangle, phase,
					origin, indentation, row);
				if (!(actual == expected) || original.updates != migrated.updates || original.updatedWidth != migrated.updatedWidth ||
					actualSurface.measures != expectedSurface.measures || actualSurface.fills != expectedSurface.fills ||
					!(actualSurface.filled == expectedSurface.filled) || actualSurface.colour != expectedSurface.colour) {
					std::fprintf(stderr, "Multiline annotation differed on sample=%d row=%d mode=%d\n", sample, row, mode);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_multiline_annotation_reference() {
	return NotexMultilineAnnotationReference::Compare();
}
