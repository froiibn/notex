// Preserves Scintilla's native image classes and Surface drawing ABI.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstdint>
#include <cstring>
#include <iterator>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "XPM.h"

struct XPMHeader {
	int width;
	int height;
	int colours;
	int bytesPerPixel;
};

extern "C" {
bool notex_xpm_header(const char *text, XPMHeader *header) noexcept;
bool notex_xpm_text_lines(const char *text, size_t length, void *sink, void (*append)(void *, const char *));
unsigned char notex_xpm_decode(const char *const *lines, XPMHeader header, unsigned char *pixels,
	uint32_t *palette) noexcept;
void notex_xpm_draw(const unsigned char *pixels, int width, int height, int originX, int originY,
	int transparent, void *sink, void (*draw)(void *, int, int, int, int));
void notex_rgba_set_pixel(unsigned char *dest, uint32_t rgba) noexcept;
void notex_rgba_to_bgra(unsigned char *dest, const unsigned char *source, size_t count) noexcept;
}

namespace Scintilla::Internal {

ColourRGBA XPM::ColourFromCode(int code) const noexcept {
	return colourCodeTable[code];
}

void XPM::FillRun(Surface *surface, int code, int startX, int y, int x) const {
	if (code != codeTransparent && startX != x)
		surface->FillRectangle(PRectangle::FromInts(startX, y, x, y + 1), ColourFromCode(code));
}

XPM::XPM(const char *text) { Init(text); }
XPM::XPM(const char *const *lines) { Init(lines); }

void XPM::Init(const char *text) {
	if (text && std::memcmp(text, "/* X", 4) == 0 && std::memcmp(text, "/* XPM */", 9) == 0) {
		const auto lines = LinesFormFromTextForm(text);
		if (!lines.empty())
			Init(lines.data());
	} else {
		Init(reinterpret_cast<const char *const *>(text));
	}
}

void XPM::Init(const char *const *lines) {
	height = 1;
	width = 1;
	nColours = 1;
	pixels.clear();
	codeTransparent = ' ';
	if (!lines)
		return;
	std::fill(std::begin(colourCodeTable), std::end(colourCodeTable), black);
	XPMHeader header{};
	if (!notex_xpm_header(lines[0], &header))
		return;
	width = header.width;
	height = header.height;
	nColours = header.colours;
	pixels.resize(static_cast<size_t>(width) * height);
	if (header.bytesPerPixel != 1)
		return;
	uint32_t palette[colourTableSize];
	std::fill(std::begin(palette), std::end(palette), static_cast<uint32_t>(black.AsInteger()));
	codeTransparent = static_cast<char>(notex_xpm_decode(lines, header, pixels.data(), palette));
	for (size_t index = 0; index < colourTableSize; ++index)
		colourCodeTable[index] = ColourRGBA(static_cast<int>(palette[index]));
}

void XPM::Draw(Surface *surface, const PRectangle &rect) {
	if (pixels.empty())
		return;
	const int startY = static_cast<int>(rect.top + ((rect.Height() - height) / 2));
	const int startX = static_cast<int>(rect.left + ((rect.Width() - width) / 2));
	struct DrawState {
		XPM *image;
		Surface *surface;
	} state{this, surface};
	notex_xpm_draw(pixels.data(), width, height, startX, startY, codeTransparent, &state,
		[](void *context, int code, int first, int y, int last) {
			const auto &state = *static_cast<const DrawState *>(context);
			state.image->FillRun(state.surface, code, first, y, last);
		});
}

ColourRGBA XPM::PixelAt(int x, int y) const noexcept {
	if (pixels.empty() || x < 0 || x >= width || y < 0 || y >= height)
		return {0, 0, 0, 0};
	return ColourFromCode(pixels[static_cast<size_t>(y) * width + x]);
}

std::vector<const char *> XPM::LinesFormFromTextForm(const char *text) {
	std::vector<const char *> lines;
	if (!notex_xpm_text_lines(text, std::strlen(text), &lines, [](void *sink, const char *line) {
		static_cast<std::vector<const char *> *>(sink)->push_back(line);
	})) {
		lines.clear();
	}
	return lines;
}

RGBAImage::RGBAImage(int width_, int height_, float scale_, const unsigned char *pixels) :
	height(height_), width(width_), scale(scale_) {
	if (pixels)
		pixelBytes.assign(pixels, pixels + CountBytes());
	else
		pixelBytes.resize(CountBytes());
}

RGBAImage::RGBAImage(const XPM &image) :
	height(image.GetHeight()), width(image.GetWidth()), scale(1) {
	pixelBytes.resize(CountBytes());
	for (int y = 0; y < height; ++y) {
		for (int x = 0; x < width; ++x)
			SetPixel(x, y, image.PixelAt(x, y));
	}
}

float RGBAImage::GetScaledHeight() const noexcept { return static_cast<float>(height) / scale; }
float RGBAImage::GetScaledWidth() const noexcept { return static_cast<float>(width) / scale; }
int RGBAImage::CountBytes() const noexcept { return width * height * bytesPerPixel; }
const unsigned char *RGBAImage::Pixels() const noexcept { return pixelBytes.data(); }

void RGBAImage::SetPixel(int x, int y, ColourRGBA colour) noexcept {
	const auto pixel = static_cast<ptrdiff_t>(y) * width + x;
	if (pixel >= 0 && static_cast<size_t>(pixel) < pixelBytes.size() / bytesPerPixel)
		notex_rgba_set_pixel(pixelBytes.data() + pixel * bytesPerPixel, static_cast<uint32_t>(colour.AsInteger()));
}

void RGBAImage::BGRAFromRGBA(unsigned char *dest, const unsigned char *source, size_t count) noexcept {
	notex_rgba_to_bgra(dest, source, count);
}

RGBAImageSet::RGBAImageSet() = default;

void RGBAImageSet::Clear() noexcept {
	images.clear();
	height = width = -1;
}

void RGBAImageSet::AddImage(int ident, std::unique_ptr<RGBAImage> image) {
	images[ident] = std::move(image);
	height = width = -1;
}

RGBAImage *RGBAImageSet::Get(int ident) {
	const auto found = images.find(ident);
	return found == images.end() ? nullptr : found->second.get();
}

int RGBAImageSet::GetHeight() const noexcept {
	if (height < 0) {
		for (const auto &entry : images)
			height = std::max(height, entry.second->GetHeight());
	}
	return std::max(height, 0);
}

int RGBAImageSet::GetWidth() const noexcept {
	if (width < 0) {
		for (const auto &entry : images)
			width = std::max(width, entry.second->GetWidth());
	}
	return std::max(width, 0);
}

}
