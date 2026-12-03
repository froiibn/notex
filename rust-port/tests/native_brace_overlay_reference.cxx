// Compare temporary original and migrated layout styles over repeated paints.

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <vector>

#include "Position.h"

namespace NotexBraceOverlayReference {

struct ForwardRange {
	Sci::Position start;
	Sci::Position end;
	Sci::Position First() const noexcept { return start; }
	Sci::Position Last() const noexcept { return end; }
	bool ContainsCharacter(Sci::Position pos) const noexcept { return pos >= start && pos < end; }
};

struct Layout {
	std::unique_ptr<unsigned char[]> styles;
	unsigned char bracePreviousStyles[2] = {11, 19};
	int xHighlightGuide = 17;
	explicit Layout(const std::vector<unsigned char> &initial) : styles(std::make_unique<unsigned char[]>(initial.size())) {
		std::copy(initial.begin(), initial.end(), styles.get());
	}
	bool Same(const Layout &other, size_t length) const noexcept {
		return xHighlightGuide == other.xHighlightGuide && bracePreviousStyles[0] == other.bracePreviousStyles[0] &&
			bracePreviousStyles[1] == other.bracePreviousStyles[1] &&
			std::equal(styles.get(), styles.get() + length, other.styles.get());
	}
};

namespace Original {
struct LineLayout : Layout {
	using Layout::Layout;
	void SetBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[], char bracesMatchStyle, int xHighlight, bool ignoreStyle);
	void RestoreBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[], bool ignoreStyle);
};

#include "notex_reference_brace_overlay.inc"

}

namespace Ported {
struct LineLayout : Layout {
	using Layout::Layout;
	void SetBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[], char bracesMatchStyle, int xHighlight, bool ignoreStyle);
	void RestoreBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[], bool ignoreStyle);
};

#include "notex_brace_overlay_adapter.inc"

}

bool Compare() {
	uint32_t random = 0x7a33e12d;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 512; ++sample) {
		const Sci::Position length = sample % 97;
		const Sci::Position start = sample % 19 - 2;
		const ForwardRange range{start, start + length};
		std::vector<unsigned char> initial(length + 2);
		for (auto &byte : initial)
			byte = static_cast<unsigned char>(next());
		Original::LineLayout original(initial);
		Ported::LineLayout migrated(initial);
		for (int item = 0; item < 20; ++item) {
			const Sci::Position left = item < 5 ? start + item - 1 : start + static_cast<Sci::Position>(next() % (length + 7)) - 3;
			const Sci::Position right = item % 3 == 0 ? left : item % 3 == 1 ? range.end :
				start + static_cast<Sci::Position>(next() % (length + 7)) - 3;
			const Sci::Position braces[2] = {left, right};
			const char style = static_cast<char>(next());
			const int guide = static_cast<int>(next() % 256) - 32;
			for (const bool ignore : {false, true}) {
				original.SetBracesHighlight(range, braces, style, guide, ignore);
				migrated.SetBracesHighlight(range, braces, style, guide, ignore);
				if (!original.Same(migrated, initial.size())) {
					std::fprintf(stderr, "Brace overlay set differed on sample=%d case=%d ignore=%d\n", sample, item, ignore);
					return false;
				}
				original.RestoreBracesHighlight(range, braces, ignore);
				migrated.RestoreBracesHighlight(range, braces, ignore);
				if (!original.Same(migrated, initial.size())) {
					std::fprintf(stderr, "Brace overlay restore differed on sample=%d case=%d ignore=%d\n", sample, item, ignore);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_brace_overlay_reference() {
	return NotexBraceOverlayReference::Compare();
}
