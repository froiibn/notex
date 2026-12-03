// Compare packed annotations with original Scintilla and exercise safe resize edges.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <string>
#include <cstdio>
#include <forward_list>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "CellBuffer.h"
#include "PerLine.h"
#undef SCINTILLATYPES_H
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef CELLBUFFER_H
#undef PERLINE_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/CellBuffer.h"
#include "PerLine.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(const Port::LineAnnotation &port, const Original::LineAnnotation &original) {
	if (port.Empty() != original.Empty())
		return false;
	for (Sci::Line line = -1; line < 70; ++line) {
		const auto length = port.Length(line);
		if (length != original.Length(line) || port.Lines(line) != original.Lines(line) ||
			port.Style(line) != original.Style(line) || port.MultipleStyles(line) != original.MultipleStyles(line))
			return false;
		const auto a = port.Text(line);
		const auto b = original.Text(line);
		if ((!a != !b) || (a && std::memcmp(a, b, length) != 0))
			return false;
		const auto stylesA = port.Styles(line);
		const auto stylesB = original.Styles(line);
		if ((!stylesA != !stylesB) || (stylesA && std::memcmp(stylesA, stylesB, length) != 0))
			return false;
	}
	return true;
}

bool SafeResize() {
	Port::LineAnnotation port;
	port.SetText(0, "annotation");
	port.SetStyle(0, 256);
	const auto text = port.Text(0);
	const auto initial = port.Styles(0);
	if (!initial || port.Length(0) != 10 || port.Lines(0) != 1 || !port.MultipleStyles(0) ||
		std::string_view(text, 10) != "annotation" || std::any_of(initial, initial + 10, [](unsigned char byte) { return byte != 0; }))
		return false;
	const unsigned char styles[]{1, 2, 3, 4, 5, 6, 7, 8, 9, 10};
	port.SetStyles(0, styles);
	if (port.Text(0) != text || port.Styles(0) != initial || std::memcmp(port.Styles(0), styles, sizeof styles) != 0)
		return false;
	port.SetStyles(0, nullptr);
	if (std::any_of(initial, initial + 10, [](unsigned char byte) { return byte != 0; }))
		return false;
	// The zero style tail supplies a terminator for this aliased text input.
	port.SetText(0, port.Text(0));
	if (std::string_view(port.Text(0), port.Length(0)) != "annotation" || port.Lines(0) != 1)
		return false;
	const std::string rows(32'767, '\n');
	try {
		port.SetText(0, rows.c_str());
		return false;
	} catch (const std::length_error &) {
		return std::string_view(port.Text(0), port.Length(0)) == "annotation" && port.Lines(0) == 1;
	}
}

bool Compare() {
	Port::LineAnnotation nearLimit;
	Original::LineAnnotation originalLimit;
	const std::string rowBoundary(32'766, '\n');
	nearLimit.SetText(1, rowBoundary.c_str());
	originalLimit.SetText(1, rowBoundary.c_str());
	if (!Same(nearLimit, originalLimit) || nearLimit.Lines(1) != 32'767 || !SafeResize())
		return false;
	uint32_t random = 0x727345b1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	const std::string texts[] = {"", "a", "a\n", "line\r\nnext", "\xce\xbb\n\nend", "\xf0\x9f\x91\x8b",
		std::string(4096, 'q')};
	for (int sample = 0; sample < 96; ++sample) {
		Port::LineAnnotation port;
		Original::LineAnnotation original;
		std::vector<unsigned char> styles(4096);
		for (auto &style : styles)
			style = static_cast<unsigned char>(next());
		for (int step = 0; step < 160; ++step) {
			const auto line = static_cast<Sci::Line>(next() % 16);
			const auto action = next() % 12;
			switch (action) {
			case 0:
				port.ClearAll();
				original.ClearAll();
				break;
			case 1:
				port.InsertLine(line);
				original.InsertLine(line);
				break;
			case 2: {
				const auto count = static_cast<Sci::Line>(1 + next() % 3);
				port.InsertLines(line, count);
				original.InsertLines(line, count);
				break;
			}
			case 3:
				port.RemoveLine(line);
				original.RemoveLine(line);
				break;
			case 4:
				port.SetText(line, nullptr);
				original.SetText(line, nullptr);
				break;
			case 5:
			case 6: {
				const int style = static_cast<int>(next() % 256);
				port.SetStyle(line, style);
				original.SetStyle(line, style);
				break;
			}
			case 7:
			case 8:
				port.SetStyles(line, styles.data());
				original.SetStyles(line, styles.data());
				break;
			default: {
				const auto &text = texts[next() % (sizeof(texts) / sizeof(texts[0]))];
				port.SetText(line, text.c_str());
				original.SetText(line, text.c_str());
				break;
			}
			}
			if (!Same(port, original)) {
				std::fprintf(stderr, "Annotation sample %d, step %d, action %u\n", sample, step, action);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_annotations_reference() noexcept {
	try {
		return Compare();
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Annotation reference: %s\n", error.what());
		return false;
	}
}

