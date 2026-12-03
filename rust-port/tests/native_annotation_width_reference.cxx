// Compare native width measurement requests and results for LF-delimited annotations.

#include <array>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace NotexAnnotationWidthReference {

struct Font { int style; };
struct FontReference { Font font; const Font *get() const noexcept { return &font; } };
struct ViewStyle {
	struct Style { FontReference font; };
	std::array<Style, 64> styles{};
	ViewStyle() {
		for (size_t index = 0; index < styles.size(); ++index)
			styles[index].font.font.style = static_cast<int>(index);
	}
};

struct StyledText {
	const char *text;
	size_t length;
	const unsigned char *styles;
	bool multipleStyles;
	size_t style;
	size_t LineLength(size_t start) const noexcept {
		size_t end = start;
		while (end < length && text[end] != '\n')
			++end;
		return end - start;
	}
};

struct Event {
	bool multiple;
	int style;
	size_t start;
	size_t length;
	bool operator==(const Event &other) const noexcept {
		return multiple == other.multiple && style == other.style && start == other.start && length == other.length;
	}
};

struct Surface {
	const char *text;
	size_t fail;
	std::vector<Event> events;
	void Record(bool multiple, int style, const char *start, size_t length) {
		if (events.size() == fail)
			throw std::runtime_error("injected annotation row width failure");
		events.push_back({multiple, style, static_cast<size_t>(start - text), length});
	}
	double WidthText(const Font *font, std::string_view row) {
		Record(false, font->style, row.data(), row.size());
		return row.size() * 1.75 + font->style / 8.0 - 6;
	}
};

int WidthStyledText(Surface *surface, const ViewStyle &, int offset,
	const char *text, const unsigned char *styles, size_t length) {
	const int style = length ? styles[0] + offset : offset;
	surface->Record(true, style, text, length);
	return static_cast<int>(length * 3) + style - 12;
}

namespace Original {
#include "notex_reference_annotation_width.inc"
}

namespace Ported {
#include "notex_annotation_width_adapter.inc"
}

template <bool ported>
int Measure(Surface &surface, const ViewStyle &view, int offset, const StyledText &text) {
	try {
		if constexpr (ported) {
			return Ported::WidestLineWidth(&surface, view, offset, text);
		} else {
			return Original::WidestLineWidth(&surface, view, offset, text);
		}
	} catch (const std::runtime_error &error) {
		return std::string_view(error.what()) == "injected annotation row width failure" ? -1 : -2;
	}
}

bool CompareCase(const ViewStyle &view, int offset, const StyledText &text, size_t failure = static_cast<size_t>(-1)) {
	Surface original{text.text, failure, {}};
	Surface migrated{text.text, failure, {}};
	const int expected = Measure<false>(original, view, offset, text);
	const int actual = Measure<true>(migrated, view, offset, text);
	return actual == expected && migrated.events == original.events;
}

bool Compare() {
	const ViewStyle view;
	uint32_t random = 0x29ac750e;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 1024; ++sample) {
		const size_t length = sample % 27 ? sample % 171 : 513;
		std::string bytes(length + 1, '\0');
		std::vector<unsigned char> styles(length + 1);
		for (size_t index = 0; index < length; ++index) {
			bytes[index] = index % 7 == 0 ? '\n' : index % 11 == 0 ? '\r' : static_cast<char>(next());
			styles[index] = static_cast<unsigned char>(next() % 23);
		}
		for (size_t query = 0; query < 16; ++query) {
			const size_t start = query ? next() % (length + 1) : 0;
			const size_t count = query ? next() % (length - start + 1) : length;
			for (const bool multiple : {false, true}) {
				const StyledText text{bytes.data() + start, count, styles.data() + start, multiple, sample % 29};
				if (!CompareCase(view, static_cast<int>(sample % 16), text)) {
					std::fprintf(stderr, "Annotation width differed on sample=%zu query=%zu multiple=%d\n", sample, query, multiple);
					return false;
				}
			}
		}
	}
	const std::string rows = "\nfirst\r\n\n\nsecond\nthird\n";
	const std::vector<unsigned char> styles(rows.size(), 2);
	for (size_t failure = 0; failure < 8; ++failure) {
		for (const bool multiple : {false, true}) {
			const StyledText text{rows.data(), rows.size(), styles.data(), multiple, 5};
			if (!CompareCase(view, 7, text, failure))
				return false;
		}
	}
	return true;
}

}

extern "C" bool notex_compare_annotation_width_reference() {
	return NotexAnnotationWidthReference::Compare();
}
