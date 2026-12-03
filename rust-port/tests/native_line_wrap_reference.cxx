// Compare wrap policy with the original method over deterministic document boundaries.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <iterator>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "../engine/scintilla_line_wrap_ffi.h"

namespace NotexLineWrapReference {

using XYPOSITION = double;
constexpr int CpUtf8 = 65001;
enum class Wrap { None, Word, Char, WhiteSpace };

struct Document {
	std::vector<Sci::Position> boundaries{0};
	Sci::Position start = 0;
	int dbcsCodePage = 0;

	Sci::Position NextPosition(Sci::Position position, int direction) const noexcept {
		const auto local = position - start;
		if (direction > 0) {
			const auto next = std::upper_bound(boundaries.begin(), boundaries.end(), local);
			return start + (next == boundaries.end() ? boundaries.back() : *next);
		}
		const auto next = std::lower_bound(boundaries.begin(), boundaries.end(), local);
		return start + (next == boundaries.begin() ? boundaries.front() : *(next - 1));
	}

	Sci::Position MovePositionOutsideChar(Sci::Position position, int direction) const noexcept {
		const auto local = position - start;
		if (std::binary_search(boundaries.begin(), boundaries.end(), local))
			return position;
		return NextPosition(position, direction);
	}
};

bool IsBreakSpace(int ch) noexcept { return ch >= 0 && ch <= ' '; }

// Both paths use the same combining-character callback. The real application
// supplies Scintilla's native Unicode categorization and document traversal.
bool DiscardLastCombinedCharacter(std::string_view &text) noexcept {
	auto shortened = text;
	while (shortened.size() > 4) {
		const auto end = shortened.size();
		std::size_t first = end - 1;
		while (first > 0 && (static_cast<unsigned char>(shortened[first]) & 0xc0) == 0x80)
			--first;
		const auto last = shortened.substr(first);
		const bool extend = last == "\xcc\x81" || last == "\xe2\x80\x8d" || last == "\xf0\x9f\x8f\xbd";
		shortened.remove_suffix(end - first);
		if (!extend) {
			text = shortened;
			return true;
		}
	}
	return false;
}

struct LineLayout {
	std::string chars;
	std::vector<unsigned char> styles;
	std::vector<double> positions{0};
	std::vector<Sci::Position> starts;
	int lines = 0;
	Sci::Position numCharsInLine = 0;
	double wrapIndent = 0.0;

	double GetPosition(Sci::Position position) const noexcept { return positions[position]; }
	void AddLineStart(Sci::Position position) { starts.push_back(position); ++lines; }
	void WrapLine(const Document *document, Sci::Position posLineStart, Wrap wrapState, XYPOSITION wrapWidth);
};

#include "notex_reference_line_wrap.inc"

}

namespace {

namespace Reference = NotexLineWrapReference;

struct Context {
	const Reference::LineLayout &layout;
	const Reference::Document &document;
	std::vector<Sci::Position> starts;
	size_t limit;
};

constexpr LineWrapOperations operations{
	[](void *state, Sci::Position byte) noexcept {
		return static_cast<Context *>(state)->layout.GetPosition(byte);
	},
	[](void *state, Sci::Position byte, int direction, bool outside) noexcept {
		const auto &document = static_cast<Context *>(state)->document;
		const auto position = byte + document.start;
		const auto moved = outside ? document.MovePositionOutsideChar(position, direction) :
			document.NextPosition(position, direction);
		return moved - document.start;
	},
	[](void *state, Sci::Position start, Sci::Position length) noexcept {
		const auto &line = static_cast<Context *>(state)->layout;
		std::string_view text(line.chars.data() + start, length);
		return Reference::DiscardLastCombinedCharacter(text) ? static_cast<Sci::Position>(text.size()) : length;
	},
	[](void *state, Sci::Position start) noexcept {
		auto &context = *static_cast<Context *>(state);
		if (context.starts.size() == context.limit)
			return false;
		context.starts.push_back(start);
		return true;
	},
};

bool Compare() {
	using namespace std::literals;
	constexpr std::string_view utf8[] = {"q", " " , "\t", "\0"sv, "\xce\xbb", "e", "\xcc\x81",
		"\xf0\x9f\x91\x8b", "\xf0\x9f\x8f\xbd", "\xe2\x80\x8d", "\xe6\xbc\xa2"};
	constexpr std::string_view dbcs[] = {"a", " ", "\t", "\0"sv, "\x82\xa0", "\x95\x5c", "\x83\x40", "\xff"};
	constexpr std::string_view sbcs[] = {"a", " ", "\t", "\0"sv, "\r", "\x80", "\xff", "b"};
	uint32_t random = 0x65b82ac3;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int codePage : {0, 932, Reference::CpUtf8}) {
		for (int sample = 0; sample < 200; ++sample) {
			Reference::Document document;
			document.dbcsCodePage = codePage;
			document.start = sample * 17;
			Reference::LineLayout layout;
			const auto count = next() % 52;
			double x = 0;
			for (size_t atom = 0; atom < count; ++atom) {
				const auto index = next();
				const std::string_view bytes = codePage == Reference::CpUtf8 ? utf8[index % std::size(utf8)] :
					(codePage == 932 ? dbcs[index % std::size(dbcs)] : sbcs[index % std::size(sbcs)]);
				const auto style = static_cast<unsigned char>(next() % 4);
				x += (next() % 32) / 4.0;
				layout.chars.append(bytes);
				for (size_t byte = 0; byte < bytes.size(); ++byte) {
					layout.styles.push_back(style);
					layout.positions.push_back(x);
				}
				document.boundaries.push_back(static_cast<Sci::Position>(layout.chars.size()));
			}
			layout.numCharsInLine = static_cast<Sci::Position>(layout.chars.size());
			layout.wrapIndent = static_cast<double>(next() % 9) / 2.0;
			for (int mode = 0; mode < 4; ++mode) {
				for (double width : {0.0, 0.5, 1.0, 3.0, 5.5, 9.0, 14.0, 22.5, 100.0}) {
					layout.starts.clear();
					layout.WrapLine(&document, document.start, static_cast<Reference::Wrap>(mode), width);
					const LineWrapRequest request{reinterpret_cast<const unsigned char *>(layout.chars.data()),
						layout.styles.data(), layout.numCharsInLine, width, layout.wrapIndent, mode,
						codePage == Reference::CpUtf8};
					Context port{layout, document, {}, static_cast<size_t>(layout.numCharsInLine)};
					port.starts.reserve(port.limit);
					if (!notex_line_wrap(&request, &port, &operations) || layout.starts != port.starts ||
						static_cast<size_t>(layout.lines) != port.starts.size() + 1) {
						std::fprintf(stderr, "Line wrap %d sample %d, mode %d, width %.2f\n", codePage, sample, mode, width);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_line_wrap_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
