// Oracle for the Rust port of Scintilla's Direct2D surface (src/sci/win32/surface_d2d.rs):
// what it takes to use the original SurfaceD2D.cxx, which is compiled beside this file
// unchanged. Drawing goes through the functions of native_sci_surface_gdi_oracle.cxx, which
// work on any surface. The build gives the functions that the editor window's oracle has
// too another name, here and in the original (engine/sci_scintilla_win_reference.rs).
//
// Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include "scintilla/include/ScintillaTypes.h"
#include "scintilla/src/Debugging.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/UniConversion.h"
#include "scintilla/win32/WinTypes.h"
#include "scintilla/win32/PlatWin.h"

// SurfaceD2D.h expects this.
using Microsoft::WRL::ComPtr;

#include "scintilla/win32/SurfaceD2D.h"

using namespace Scintilla;
using namespace Scintilla::Internal;

namespace Scintilla::Internal {

// The names under which the window's oracle knows `Font::Allocate` and `Surface::Allocate`.
std::shared_ptr<Font> NotexD2dFont(const FontParameters &fp) { return Font::Allocate(fp); }
std::unique_ptr<Surface> NotexD2dSurface(Technology technology) { return Surface::Allocate(technology); }

}

namespace {

using OwnedFont = std::shared_ptr<Font>;

// The line of a test. `fonts` and `widths` have an entry for each byte.
struct ScreenLine final : public IScreenLine {
	std::string_view text;
	double width;
	double height;
	double tabWidth;
	double tabMinimum;
	const OwnedFont *const *fonts;
	const double *widths;

	std::string_view Text() const override { return text; }
	size_t Length() const override { return text.length(); }
	size_t RepresentationCount() const override {
		return std::count_if(widths, widths + text.length(), [](double w) noexcept { return w > 0; });
	}
	XYPOSITION Width() const override { return width; }
	XYPOSITION Height() const override { return height; }
	XYPOSITION TabWidth() const override { return tabWidth; }
	XYPOSITION TabWidthMinimumPixels() const override { return tabMinimum; }
	const Font *FontOfPosition(size_t position) const override { return fonts[position]->get(); }
	XYPOSITION RepresentationWidth(size_t position) const override { return widths[position]; }
	XYPOSITION TabPositionAfter(XYPOSITION xPosition) const override {
		return (std::floor((xPosition + tabMinimum) / tabWidth) + 1) * tabWidth;
	}
};

}

extern "C" {

int notex_d2d_original_load() { return LoadD2D(); }
void notex_d2d_original_release() { ReleaseD2D(); }
// Borrowed, like the pointers of the original.
void *notex_d2d_original_factory() { return pD2DFactory; }
void *notex_d2d_original_write_factory() { return pIDWriteFactory; }


// Go on with another factory, which keeps nothing of what was drawn before.
void notex_d2d_original_replace_factory(ID2D1Factory1 *factory) {
	LoadD2D();
	factory->AddRef();
	if (pD2DFactory)
		pD2DFactory->Release();
	pD2DFactory = factory;
}

Surface *notex_d2d_original_surface() { return Surface::Allocate(Technology::DirectWrite).release(); }

OwnedFont *notex_d2d_original_font(const char *faceName, double size, int weight, int italic, int quality, int technology, int characterSet, const char *localeName, int stretch) {
	const FontParameters fp(faceName, size, static_cast<FontWeight>(weight), italic != 0, static_cast<FontQuality>(quality),
		static_cast<Technology>(technology), static_cast<CharacterSet>(characterSet), localeName, static_cast<FontStretch>(stretch));
	return new OwnedFont(Font::Allocate(fp));
}

// Both may be null.
void notex_d2d_original_rendering_params(Surface *surface, IDWriteRenderingParams1 *defaults, IDWriteRenderingParams1 *custom) {
	auto params = std::make_shared<RenderingParams>();
	params->defaultRenderingParams = defaults;
	params->customRenderingParams = custom;
	dynamic_cast<ISetRenderingParams &>(*surface).SetRenderingParams(params);
}

IScreenLineLayout *notex_d2d_original_layout(Surface *surface, const char *text, size_t length, const double *sizes, const OwnedFont *const *fonts, const double *widths) {
	ScreenLine line;
	line.text = std::string_view(text, length);
	line.width = sizes[0];
	line.height = sizes[1];
	line.tabWidth = sizes[2];
	line.tabMinimum = sizes[3];
	line.fonts = fonts;
	line.widths = widths;
	return surface->Layout(&line).release();
}
void notex_d2d_original_free_layout(IScreenLineLayout *layout) { delete layout; }
size_t notex_d2d_original_position(IScreenLineLayout *layout, double x, int charPosition) { return layout->PositionFromX(x, charPosition != 0); }
double notex_d2d_original_x(IScreenLineLayout *layout, size_t position) { return layout->XFromPosition(position); }

// How many intervals there are, of which as many as fit are written as left and right.
size_t notex_d2d_original_intervals(IScreenLineLayout *layout, size_t start, size_t end, double *values, size_t count) {
	const std::vector<Interval> intervals = layout->FindRangeIntervals(start, end);
	for (size_t i = 0; i < std::min(intervals.size(), count); i++) {
		values[i * 2] = intervals[i].left;
		values[i * 2 + 1] = intervals[i].right;
	}
	return intervals.size();
}

}
