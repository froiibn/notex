// Compare XPM and RGBA images with the original Scintilla C++ image classes.

#include <array>
#include <cstdint>
#include <cstring>
#include <map>
#include <memory>
#include <string>
#include <vector>

#include "Geometry.h"
namespace Scintilla::Internal { class Surface; }
#include "XPM.h"
#undef GEOMETRY_H
#undef XPM_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/Geometry.h"
namespace Scintilla::Internal { class Surface; }
#include "XPM.h"
#undef Scintilla

extern "C" void notex_xpm_draw(const unsigned char *pixels, int width, int height, int originX, int originY,
	int transparent, void *sink, void (*draw)(void *, int, int, int, int));

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(const Port::RGBAImage &port, const Original::RGBAImage &original) {
	return port.GetWidth() == original.GetWidth() && port.GetHeight() == original.GetHeight() &&
		port.GetScale() == original.GetScale() && port.GetScaledWidth() == original.GetScaledWidth() &&
		port.GetScaledHeight() == original.GetScaledHeight() && port.CountBytes() == original.CountBytes() &&
		(port.CountBytes() == 0 || std::memcmp(port.Pixels(), original.Pixels(), port.CountBytes()) == 0);
}

bool Same(const Port::XPM &port, const Original::XPM &original) {
	if (port.GetWidth() != original.GetWidth() || port.GetHeight() != original.GetHeight())
		return false;
	for (int y = -1; y <= port.GetHeight(); ++y) {
		for (int x = -1; x <= port.GetWidth(); ++x) {
			if (port.PixelAt(x, y).AsInteger() != original.PixelAt(x, y).AsInteger())
				return false;
		}
	}
	return Same(Port::RGBAImage(port), Original::RGBAImage(original));
}

bool Images() {
	uint32_t random = 0x2a7a81db;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 1200; ++sample) {
		const unsigned int width = 1 + next() % 23;
		const unsigned int height = 1 + next() % 12;
		std::vector<std::string> lines{
			std::to_string(width) + " " + std::to_string(height) + " 5 1",
			"  c None", ". c #abCDEF", "+ c #010205", "o c #c0E930", "Z c #abcdef",
		};
		for (unsigned int y = 0; y < height; ++y) {
			std::string row(width, ' ');
			for (char &byte : row)
				byte = " .+oZ"[next() % 5];
			lines.push_back(row);
		}
		std::string text = "/* XPM */\nstatic const char * icon[] = {\n";
		std::vector<const char *> pointers;
		for (const std::string &line : lines) {
			pointers.push_back(line.c_str());
			text += "\"" + line + "\",\n";
		}
		text += "};\n";
		if (!Same(Port::XPM(pointers.data()), Original::XPM(pointers.data())) ||
		    !Same(Port::XPM(text.c_str()), Original::XPM(text.c_str())))
			return false;
		if (sample % 13 == 0) {
			// Scintilla's marker message also accepts the native pointer-array form.
			const auto *raw = reinterpret_cast<const char *>(pointers.data());
			if (!Same(Port::XPM(raw), Original::XPM(raw)))
				return false;
		}
	}
	const char *const twoCharacters[] = {"2 2 1 2", "AA c #112233", "AAAA", "AAAA"};
	return Same(Port::XPM(twoCharacters), Original::XPM(twoCharacters));
}

bool PixelOperations() {
	std::vector<unsigned char> input;
	for (int alpha = 0; alpha <= 255; ++alpha) {
		for (int value = 0; value <= 255; ++value) {
			for (int byte : {value, 255 - value, value ^ alpha, alpha})
				input.push_back(static_cast<unsigned char>(byte));
		}
	}
	auto before = input;
	auto after = input;
	Port::RGBAImage::BGRAFromRGBA(after.data(), input.data(), input.size() / 4);
	Original::RGBAImage::BGRAFromRGBA(before.data(), input.data(), input.size() / 4);
	if (before != after)
		return false;
	Port::RGBAImage::BGRAFromRGBA(after.data(), after.data(), after.size() / 4);
	Original::RGBAImage::BGRAFromRGBA(before.data(), before.data(), before.size() / 4);
	if (before != after)
		return false;
	Port::RGBAImage port(8, 8, 1.25f, input.data());
	Original::RGBAImage original(8, 8, 1.25f, input.data());
	for (int i = 0; i < 64; ++i) {
		const int colour = (i << 24) | ((255 - i) << 16) | 0x482d;
		port.SetPixel(i % 8, i / 8, Port::ColourRGBA(colour));
		original.SetPixel(i % 8, i / 8, Original::ColourRGBA(colour));
	}
	return Same(port, original);
}

bool ImageSet() {
	Port::RGBAImageSet port;
	Original::RGBAImageSet original;
	if (port.Get(1) || original.Get(1) || port.GetWidth() != original.GetWidth() ||
	    port.GetHeight() != original.GetHeight())
		return false;
	for (const int ident : {1, 2, 3, 1}) {
		port.AddImage(ident, std::make_unique<Port::RGBAImage>(ident + 1, 4 - ident, 1.0f, nullptr));
		original.AddImage(ident, std::make_unique<Original::RGBAImage>(ident + 1, 4 - ident, 1.0f, nullptr));
		if (!Same(*port.Get(ident), *original.Get(ident)) || port.GetWidth() != original.GetWidth() ||
		    port.GetHeight() != original.GetHeight())
			return false;
	}
	port.Clear();
	original.Clear();
	return port.GetWidth() == original.GetWidth() && port.GetHeight() == original.GetHeight();
}

bool DrawRuns() {
	using Run = std::array<int, 4>;
	std::vector<Run> actual;
	const std::array<unsigned char, 18> pixels{'a', 'a', ' ', 'b', 'b', 'c', ' ', ' ', 'c',
		'c', 'a', ' ', 'a', 'a', 'a', 'a', 'a', 'a'};
	notex_xpm_draw(pixels.data(), 6, 3, -2, 3, ' ', &actual,
		[](void *sink, int code, int first, int y, int last) {
			static_cast<std::vector<Run> *>(sink)->push_back({code, first, y, last});
		});
	const std::vector<Run> expected{{'a', -2, 3, 0}, {'b', 1, 3, 3}, {'c', 3, 3, 4},
		{'c', 0, 4, 2}, {'a', 2, 4, 3}, {'a', -2, 5, 4}};
	return actual == expected;
}

}

extern "C" bool notex_compare_images_reference() noexcept {
	try {
		return Images() && PixelOperations() && ImageSet() && DrawRuns();
	} catch (...) {
		return false;
	}
}
