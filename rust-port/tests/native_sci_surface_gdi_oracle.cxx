// Oracle for the Rust port of Scintilla's GDI surface (src/sci/win32/surface_gdi.rs): a
// function for each kind of call of the original SurfaceGDI.cxx, which is compiled beside it
// unchanged. tests/sci_surface_gdi_oracle_reference.rs wraps them in the drawing contract of
// the port, so the same test drives both. It is in the archive of the editor window's
// oracle, whose PlatWin.cxx it uses and which draws with this surface too.
//
// A result of 0 tells of an exception, which is not passed on to Rust.
//
// Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include <cstdint>
#include <memory>
#include <optional>
#include <string_view>
#include <vector>

#include <windows.h>

#include "scintilla/include/ScintillaTypes.h"
#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/UniConversion.h"
#include "scintilla/win32/WinTypes.h"
#include "scintilla/win32/PlatWin.h"
#include "scintilla/win32/SurfaceGDI.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

namespace {

using OwnedFont = std::shared_ptr<Font>;

struct ForeignFont : public Font {};

PRectangle Rectangle4(const double *values) noexcept { return PRectangle(values[0], values[1], values[2], values[3]); }
ColourRGBA Rgba(uint32_t colour) noexcept { return ColourRGBA(static_cast<int>(colour)); }

template <typename Action>
int Try(Action action) noexcept {
	try {
		action();
		return 1;
	} catch (...) {
		return 0;
	}
}

}

extern "C" {

Surface *notex_gdi_original_surface() { return SurfaceGDI_Allocate().release(); }
void notex_gdi_original_free(Surface *surface) { delete surface; }
void notex_gdi_original_init(Surface *surface, void *wid) { surface->Init(wid); }
void notex_gdi_original_init_drawing(Surface *surface, void *sid, void *wid) { surface->Init(sid, wid); }
Surface *notex_gdi_original_pixmap(Surface *surface, int width, int height) { return surface->AllocatePixMap(width, height).release(); }
void notex_gdi_original_mode(Surface *surface, int codePage, int bidiR2L) { surface->SetMode(SurfaceMode(codePage, bidiR2L != 0)); }

int notex_gdi_original_ask(Surface *surface, int question, int value) {
	switch (question) {
	case 0: return surface->SupportsFeature(static_cast<Supports>(value));
	case 1: return surface->Initialised();
	case 2: return surface->LogPixelsY();
	case 3: return surface->PixelDivisions();
	case 4: return surface->DeviceHeightFont(value);
	default: return surface->Layout(nullptr) != nullptr;
	}
}

void notex_gdi_original_state(Surface *surface, int change) {
	switch (change) {
	case 0: surface->Release(); break;
	case 1: surface->PopClip(); break;
	case 2: surface->FlushCachedState(); break;
	default: surface->FlushDrawing(); break;
	}
}

// `values` is a rectangle or `count` / 2 points.
void notex_gdi_original_shape(Surface *surface, int shape, const double *values, size_t count, uint32_t fill, uint32_t stroke, double width, double extra) {
	const FillStroke fillStroke(Rgba(fill), Rgba(stroke), width);
	std::vector<Point> points;
	for (size_t i = 0; i + 1 < count; i += 2)
		points.emplace_back(values[i], values[i + 1]);
	const PRectangle rc = count >= 4 ? Rectangle4(values) : PRectangle();
	switch (shape) {
	case 0: surface->LineDraw(points.at(0), points.at(1), fillStroke.stroke); break;
	case 1: surface->PolyLine(points.data(), points.size(), fillStroke.stroke); break;
	case 2: surface->Polygon(points.data(), points.size(), fillStroke); break;
	case 3: surface->RectangleDraw(rc, fillStroke); break;
	case 4: surface->RectangleFrame(rc, fillStroke.stroke); break;
	case 5: surface->FillRectangle(rc, fillStroke.fill); break;
	case 6: surface->FillRectangleAligned(rc, fillStroke.fill); break;
	case 7: surface->RoundedRectangle(rc, fillStroke); break;
	case 8: surface->AlphaRectangle(rc, extra, fillStroke); break;
	case 9: surface->Ellipse(rc, fillStroke); break;
	case 10: surface->Stadium(rc, fillStroke, static_cast<Surface::Ends>(static_cast<int>(extra))); break;
	default: surface->SetClip(rc); break;
	}
}

void notex_gdi_original_pattern(Surface *surface, const double *rc, Surface *pattern) { surface->FillRectangle(Rectangle4(rc), *pattern); }
void notex_gdi_original_copy(Surface *surface, const double *rc, double x, double y, Surface *source) {
	surface->Copy(Rectangle4(rc), Point(x, y), *source);
}
void notex_gdi_original_gradient(Surface *surface, const double *rc, const double *positions, const uint32_t *colours, size_t count, int topToBottom) {
	std::vector<ColourStop> stops;
	for (size_t i = 0; i < count; i++)
		stops.emplace_back(positions[i], Rgba(colours[i]));
	surface->GradientRectangle(Rectangle4(rc), stops, topToBottom ? Surface::GradientOptions::topToBottom : Surface::GradientOptions::leftToRight);
}
void notex_gdi_original_image(Surface *surface, const double *rc, int width, int height, const unsigned char *pixels) {
	surface->DrawRGBAImage(Rectangle4(rc), width, height, pixels);
}

// 0 not clipped, 1 clipped, 2 transparent; 3 more for UTF-8 in any mode.
int notex_gdi_original_text(Surface *surface, int kind, const double *rc, const OwnedFont *font, double ybase, const char *text, size_t length, uint32_t fore, uint32_t back) {
	return Try([=] {
		const PRectangle rcText = Rectangle4(rc);
		const Font *const pfont = font ? font->get() : nullptr;
		const std::string_view sv(text, length);
		switch (kind) {
		case 0: surface->DrawTextNoClip(rcText, pfont, ybase, sv, Rgba(fore), Rgba(back)); break;
		case 1: surface->DrawTextClipped(rcText, pfont, ybase, sv, Rgba(fore), Rgba(back)); break;
		case 2: surface->DrawTextTransparent(rcText, pfont, ybase, sv, Rgba(fore)); break;
		case 3: surface->DrawTextNoClipUTF8(rcText, pfont, ybase, sv, Rgba(fore), Rgba(back)); break;
		case 4: surface->DrawTextClippedUTF8(rcText, pfont, ybase, sv, Rgba(fore), Rgba(back)); break;
		default: surface->DrawTextTransparentUTF8(rcText, pfont, ybase, sv, Rgba(fore)); break;
		}
	});
}

// `positions` is null for the width alone.
int notex_gdi_original_measure(Surface *surface, int utf8, const OwnedFont *font, const char *text, size_t length, double *positions, double *width) {
	return Try([=] {
		const Font *const pfont = font ? font->get() : nullptr;
		const std::string_view sv(text, length);
		if (!positions)
			*width = utf8 ? surface->WidthTextUTF8(pfont, sv) : surface->WidthText(pfont, sv);
		else if (utf8)
			surface->MeasureWidthsUTF8(pfont, sv, positions);
		else
			surface->MeasureWidths(pfont, sv, positions);
	});
}

int notex_gdi_original_metric(Surface *surface, int metric, const OwnedFont *font, double *value) {
	return Try([=] {
		const Font *const pfont = font ? font->get() : nullptr;
		switch (metric) {
		case 0: *value = surface->Ascent(pfont); break;
		case 1: *value = surface->Descent(pfont); break;
		case 2: *value = surface->InternalLeading(pfont); break;
		case 3: *value = surface->Height(pfont); break;
		default: *value = surface->AverageCharWidth(pfont); break;
		}
	});
}

OwnedFont *notex_gdi_original_font(const char *faceName, double size, int weight, int italic, int quality, int technology, int characterSet, const char *localeName, int stretch) {
	OwnedFont *font = nullptr;
	Try([&] {
		const FontParameters fp(faceName, size, static_cast<FontWeight>(weight), italic != 0, static_cast<FontQuality>(quality),
			static_cast<Technology>(technology), static_cast<CharacterSet>(characterSet), localeName, static_cast<FontStretch>(stretch));
		font = new OwnedFont(FontGDI_Allocate(fp));
	});
	return font;
}

// A font of another platform.
OwnedFont *notex_gdi_original_foreign_font() { return new OwnedFont(std::make_shared<ForeignFont>()); }
void notex_gdi_original_free_font(OwnedFont *font) { delete font; }
HFONT notex_gdi_original_hfont(const OwnedFont *font) { return dynamic_cast<const FontWin &>(**font).HFont(); }
OwnedFont *notex_gdi_original_duplicate(const OwnedFont *font) { return new OwnedFont(dynamic_cast<const FontWin &>(**font).Duplicate()); }
int notex_gdi_original_character_set(const OwnedFont *font) { return static_cast<int>(dynamic_cast<const FontWin &>(**font).GetCharacterSet()); }

}
