// Native font lifetime and C++ style ABI for Rust font cache keys.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "Style.h"

struct FontKey {
	uintptr_t name;
	int weight;
	bool italic;
	int size;
	int stretch;
	int characterSet;
	int quality;
	bool checkMonospace;
};

extern "C" {
bool notex_font_keys_equal(FontKey left, FontKey right) noexcept;
bool notex_font_key_precedes(FontKey left, FontKey right) noexcept;
}

namespace Scintilla::Internal {

namespace {

FontKey Key(const FontSpecification &font) noexcept {
	return {
		reinterpret_cast<uintptr_t>(font.fontName), static_cast<int>(font.weight),
		font.italic, font.size, static_cast<int>(font.stretch),
		static_cast<int>(font.characterSet), static_cast<int>(font.extraFontFlag), font.checkMonospaced,
	};
}

int DefaultFontSize() noexcept {
	try {
		return Platform::DefaultFontSize();
	} catch (...) {
		return Style::sensibleFontSize;
	}
}

}

bool FontSpecification::operator==(const FontSpecification &other) const noexcept {
	return notex_font_keys_equal(Key(*this), Key(other));
}

bool FontSpecification::operator<(const FontSpecification &other) const noexcept {
	return notex_font_key_precedes(Key(*this), Key(other));
}

Style::Style(const char *fontName_) noexcept :
	FontSpecification(fontName_, DefaultFontSize() * FontSizeMultiplier) {
}

void Style::Copy(std::shared_ptr<Font> font_, const FontMeasurements &measurements) noexcept {
	font = std::move(font_);
	static_cast<FontMeasurements &>(*this) = measurements;
}

}
