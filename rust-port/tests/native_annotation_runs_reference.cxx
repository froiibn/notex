// Compare original and migrated styled annotation measurement and painting order.

#include <array>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace NotexAnnotationRunsReference {

using XYPOSITION = double;
enum class DrawPhase { none, background, text, both };

struct PRectangle {
	double left;
	double top;
	double right;
	double bottom;
	bool operator==(const PRectangle &other) const noexcept {
		return left == other.left && top == other.top && right == other.right && bottom == other.bottom;
	}
};

struct Font { int style; };
struct FontReference {
	Font value{};
	const Font *get() const noexcept { return &value; }
};
struct Style { FontReference font; };
struct ViewStyle {
	std::array<Style, 64> styles{};
	double maxAscent = 13.125;
	ViewStyle() {
		for (size_t index = 0; index < styles.size(); ++index)
			styles[index].font.value.style = static_cast<int>(index);
	}
};
struct StyledText {
	const char *text;
	const unsigned char *styles;
	bool multipleStyles;
	size_t style;
};

struct Event {
	bool draw;
	int style;
	std::string_view text;
	PRectangle rect{};
	double ybase = 0;
	DrawPhase phase = DrawPhase::none;
	bool operator==(const Event &other) const noexcept {
		return draw == other.draw && style == other.style && text == other.text && rect == other.rect &&
			ybase == other.ybase && phase == other.phase;
	}
};
struct Surface {
	std::vector<Event> events;
	size_t throwAt;
	explicit Surface(size_t failure) : throwAt(failure) {}
	void Record(Event event) {
		if (events.size() == throwAt)
			throw std::runtime_error("injected annotation run failure");
		events.push_back(event);
	}
	double WidthText(const Font *font, std::string_view text) {
		Record({false, font->style, text});
		return static_cast<double>(text.size()) * 1.375 + font->style / 8.0;
	}
};

void DrawTextNoClipPhase(Surface *surface, PRectangle rect, const Style &style, double ybase,
	std::string_view text, DrawPhase phase) {
	surface->Record({true, style.font.value.style, text, rect, ybase, phase});
}

namespace Original {
#include "notex_reference_annotation_runs.inc"
}

namespace Ported {
#include "notex_annotation_runs_adapter.inc"
}

template <bool ported>
int Run(Surface &surface, const ViewStyle &view, int offset, const StyledText &text,
	size_t start, size_t length, DrawPhase phase) {
	try {
		constexpr PRectangle rect{7.375, -1.5, 128.0, 20.75};
		if constexpr (ported) {
			const int width = Ported::WidthStyledText(&surface, view, offset, text.text + start, text.styles + start, length);
			Ported::DrawStyledText(&surface, view, offset, rect, text, start, length, phase);
			return width;
		} else {
			const int width = Original::WidthStyledText(&surface, view, offset, text.text + start, text.styles + start, length);
			Original::DrawStyledText(&surface, view, offset, rect, text, start, length, phase);
			return width;
		}
	} catch (const std::runtime_error &error) {
		return std::string_view(error.what()) == "injected annotation run failure" ? -1 : -2;
	}
}

bool CompareCase(const ViewStyle &view, int offset, const StyledText &text, size_t start, size_t length,
	DrawPhase phase, size_t failure = static_cast<size_t>(-1)) {
	Surface original(failure);
	Surface migrated(failure);
	const int expected = Run<false>(original, view, offset, text, start, length, phase);
	const int actual = Run<true>(migrated, view, offset, text, start, length, phase);
	return actual == expected && migrated.events == original.events;
}

bool Compare() {
	const ViewStyle view;
	uint32_t random = 0xef3d69c8;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 768; ++sample) {
		const size_t length = sample % 23 ? sample % 96 : 257;
		std::string bytes(length + 1, '\0');
		std::vector<unsigned char> styles(length + 1);
		for (size_t item = 0; item < length; ++item) {
			bytes[item] = static_cast<char>(next());
			styles[item] = sample % 23 == 0 ? static_cast<unsigned char>(item % 31) :
				static_cast<unsigned char>((item / (1 + sample % 11)) % (1 + sample % 31));
		}
		const StyledText text{bytes.data(), styles.data(), sample % 3 != 0, sample % 16};
		const int offset = sample % 17;
		for (size_t query = 0; query < 12; ++query) {
			const size_t start = query ? next() % (length + 1) : 0;
			const size_t count = query ? next() % (length - start + 1) : length;
			for (int mode = 0; mode < 4; ++mode) {
				if (!CompareCase(view, offset, text, start, count, static_cast<DrawPhase>(mode))) {
					std::fprintf(stderr, "Annotation style runs differed on sample=%zu query=%zu phase=%d\n", sample, query, mode);
					return false;
				}
			}
		}
	}
	const std::string bytes(195, 'w');
	std::array<unsigned char, 195> styles{};
	for (size_t index = 0; index < styles.size(); ++index)
		styles[index] = static_cast<unsigned char>(index % 3);
	const StyledText text{bytes.data(), styles.data(), true, 0};
	for (const size_t failure : {0u, 1u, 63u, 64u, 128u, 194u, 195u, 196u, 259u, 390u, 584u}) {
		if (!CompareCase(view, 7, text, 0, bytes.size(), DrawPhase::both, failure))
			return false;
	}
	return true;
}

}

extern "C" bool notex_compare_annotation_runs_reference() {
	return NotexAnnotationRunsReference::Compare();
}
