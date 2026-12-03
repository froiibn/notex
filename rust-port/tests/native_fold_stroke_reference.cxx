// Compare original and migrated fold/hidden line Surface stroke traces.

#include <array>
#include <cstdint>
#include <cstdio>
#include <optional>

#include "Position.h"
#include "ScintillaTypes.h"

namespace NotexFoldStrokeReference {

using namespace Scintilla;

using ColourRGBA = uint32_t;
using ColourOptional = std::optional<ColourRGBA>;
constexpr int StyleDefault = 0;

enum class Edge { top, bottom };
struct PRectangle {
	double top;
	double bottom;
};
PRectangle Side(PRectangle rectangle, Edge edge, double width) noexcept {
	return edge == Edge::top ? PRectangle{rectangle.top, rectangle.top + width} :
		PRectangle{rectangle.bottom - width, rectangle.bottom};
}

struct Stroke {
	PRectangle rectangle{};
	ColourRGBA colour = 0;
	bool operator==(const Stroke &other) const noexcept {
		return rectangle.top == other.rectangle.top && rectangle.bottom == other.rectangle.bottom && colour == other.colour;
	}
};

struct Surface {
	std::array<Stroke, 3> strokes{};
	size_t count = 0;
	void FillRectangleAligned(PRectangle rectangle, ColourRGBA colour) noexcept {
		if (count < strokes.size())
			strokes[count] = {rectangle, colour};
		++count;
	}
};

struct Contraction {
	bool expanded;
	bool visible;
	bool nextVisible;
	mutable int visibilityReads = 0;
	bool GetExpanded(Sci::Line) const noexcept { return expanded; }
	bool GetVisible(Sci::Line line) const noexcept {
		visibilityReads = visibilityReads * 10 + static_cast<int>(line);
		return line == 3 ? visible : nextVisible;
	}
};
struct Document {
	FoldLevel level;
	FoldLevel next;
	FoldLevel GetFoldLevel(Sci::Line line) const noexcept { return line == 3 ? level : next; }
};
struct EditModel {
	const Contraction *pcs;
	const Document *pdoc;
	FoldFlag foldFlags;
};
struct ViewStyle {
	struct { ColourRGBA fore; } styles[1]{{0x909090}};
	ColourOptional fold;
	ColourOptional hidden;
	ColourOptional ElementColour(Element element) const noexcept {
		return element == Element::FoldLine ? fold : hidden;
	}
};
struct LineLayout { int lines; };

namespace Original {
#include "notex_reference_fold_stroke.inc"
}

namespace Ported {
#include "notex_fold_stroke_adapter.inc"
}

bool Compare() {
	uint32_t random = 0xaf59c3db;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 512; ++sample) {
		const int base = 0x400 + static_cast<int>(next() % 6);
		const int level = base | (sample % 2 ? 0x2000 : 0) | (sample % 3 ? 0x1000 : 0);
		const int nextLevel = (base + sample % 3 - 1) | static_cast<int>(next() & 0x3f000);
		const Document document{static_cast<FoldLevel>(level), static_cast<FoldLevel>(nextLevel)};
		const FoldFlag flags = static_cast<FoldFlag>(next() & 0xff);
		const LineLayout layout{sample % 4};
		const PRectangle rectangle{sample / 8.0, sample / 8.0 + 13};
		for (int subline = -1; subline < 3; ++subline) {
			for (int mode = 0; mode < 16; ++mode) {
				Contraction original{bool(mode & 1), bool(mode & 2), bool(mode & 4)};
				Contraction migrated = original;
				ViewStyle style;
				if (mode & 8)
					style.hidden = 0x123456;
				if (sample % 2)
					style.fold = 0x102030;
				Surface expected;
				Surface actual;
				Original::DrawFoldLines(&expected, {&original, &document, flags}, style, &layout, 3, rectangle, subline);
				Ported::DrawFoldLines(&actual, {&migrated, &document, flags}, style, &layout, 3, rectangle, subline);
				if (expected.count != actual.count || expected.strokes != actual.strokes ||
					original.visibilityReads != migrated.visibilityReads) {
					std::fprintf(stderr, "Fold stroke differed on sample=%d subline=%d mode=%d\n", sample, subline, mode);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_fold_stroke_reference() {
	return NotexFoldStrokeReference::Compare();
}
