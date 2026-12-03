// Compare the native font cache key ordering and Style ABI.

#include <cstdint>
#include <memory>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
namespace Scintilla::Internal { class Font; }
#include "Style.h"
#undef SCINTILLATYPES_H
#undef GEOMETRY_H
#undef STYLE_H
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/Geometry.h"
namespace Scintilla::Internal { class Font; }
#include "../../scintilla/src/Style.h"
#undef Scintilla

namespace Scintilla::Internal::Platform { int DefaultFontSize(); }
namespace NotexReferenceScintilla::Internal::Platform {
int DefaultFontSize() { return Scintilla::Internal::Platform::DefaultFontSize(); }
}

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

template <typename Specification>
Specification Create(const char *name, uint32_t fields) {
	Specification font(name, 800 + static_cast<int>((fields >> 22) % 3) * 100);
	font.weight = static_cast<decltype(font.weight)>(100 + ((fields >> 3) & 7) * 100);
	font.stretch = static_cast<decltype(font.stretch)>(1 + ((fields >> 6) & 7));
	font.italic = (fields & 0x200) != 0;
	font.characterSet = static_cast<decltype(font.characterSet)>((fields >> 10) & 7);
	font.extraFontFlag = static_cast<decltype(font.extraFontFlag)>((fields >> 16) & 3);
	font.checkMonospaced = (fields & 0x80000) != 0;
	return font;
}

bool Compare() {
	const char names[4][8] = {"same", "same", "other", ""};
	const char *const keyNames[] = {nullptr, names[0], names[1], names[2], names[3]};
	std::vector<Port::FontSpecification> port;
	std::vector<Original::FontSpecification> original;
	uint32_t random = 0x8a37c192;
	for (int index = 0; index < 256; ++index) {
		random = random * 1664525u + 1013904223u;
		const auto name = keyNames[index % 5];
		port.push_back(Create<Port::FontSpecification>(name, random));
		original.push_back(Create<Original::FontSpecification>(name, random));
	}
	for (const char *name : keyNames) {
		port.emplace_back(name, 1000);
		original.emplace_back(name, 1000);
	}
	for (size_t a = 0; a < port.size(); ++a) {
		for (size_t b = 0; b < port.size(); ++b) {
			if ((port[a] == port[b]) != (original[a] == original[b]) ||
			    (port[a] < port[b]) != (original[a] < original[b]))
				return false;
		}
	}
	Port::Style style(names[2]);
	Original::Style reference(names[2]);
	Port::FontMeasurements metrics{};
	Original::FontMeasurements referenceMetrics{};
	metrics.ascent = referenceMetrics.ascent = 10.5;
	metrics.descent = referenceMetrics.descent = 3.25;
	metrics.aveCharWidth = referenceMetrics.aveCharWidth = 5.5;
	metrics.monospaceASCII = referenceMetrics.monospaceASCII = true;
	style.Copy(nullptr, metrics);
	reference.Copy(nullptr, referenceMetrics);
	return style.size == reference.size && style.fontName == reference.fontName &&
	       style.ascent == reference.ascent && style.descent == reference.descent &&
	       style.aveCharWidth == reference.aveCharWidth && style.monospaceASCII == reference.monospaceASCII;
}

}

extern "C" bool notex_compare_style_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
