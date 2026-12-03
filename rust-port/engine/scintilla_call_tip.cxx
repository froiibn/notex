// Scintilla source code edit control
/** @file scintilla_call_tip.cxx
 ** Native drawing and window ABI for the Rust call tip layout.
 **/
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

#include <cstddef>
#include <cstdint>
#include <cassert>
#include <cmath>

#include <string>
#include <string_view>
#include <vector>
#include <optional>
#include <memory>

#include "ScintillaTypes.h"
#include "ScintillaMessages.h"

#include "Geometry.h"
#include "Platform.h"

#include "Position.h"
#include "CallTip.h"
#include "scintilla_ffi_exceptions.h"

struct CallTipLayout {
	size_t highlightStart;
	size_t highlightEnd;
	int inset;
	int arrowWidth;
	int tabWidth;
	int lineHeight;
	double ascent;
	double leading;
	double descent;
};

struct CallTipSegment {
	int startX;
	int endX;
	int baseline;
	int top;
	double bottom;
};

struct CallTipPaint {
	bool (*measure)(void *, const char *, size_t, double *) noexcept;
	bool (*text)(void *, const CallTipSegment *, const char *, size_t, bool) noexcept;
	bool (*arrow)(void *, const CallTipSegment *, bool, bool) noexcept;
};

extern "C" {
int notex_call_tip_layout(const char *text, size_t length, const CallTipLayout *layout,
	void *context, const CallTipPaint *paint, bool draw) noexcept;
int notex_call_tip_height(const char *text, size_t length, int lineHeight, int leading, int border) noexcept;
}

using namespace Scintilla;
using namespace Scintilla::Internal;

size_t Chunk::Length() const noexcept {
	return end - start;
}

namespace {

// Grey on white
constexpr ColourRGBA colourTextAndArrow(0x80, 0x80, 0x80);
constexpr ColourRGBA colourBackground(white);

constexpr ColourRGBA silver(0xc0, 0xc0, 0xc0);

}

CallTip::CallTip() noexcept {
	wCallTip = {};
	inCallTipMode = false;
	posStartCallTip = 0;
	rectUp = PRectangle(0,0,0,0);
	rectDown = PRectangle(0,0,0,0);
	lineHeight = 1;
	offsetMain = 0;
	tabSize = 0;
	above = false;
	useStyleCallTip = false;    // for backwards compatibility

	insetX = 5;
	widthArrow = 14;
	borderHeight = 2; // Extra line for border and an empty line at top and bottom.
	verticalOffset = 1;

	colourBG = colourBackground;
	colourUnSel = colourTextAndArrow;

	colourSel = ColourRGBA(0, 0, 0x80);
	colourShade = black;
	colourLight = silver;
	codePage = 0;
	clickPlace = 0;
}

CallTip::~CallTip() {
	wCallTip.Destroy();
}

namespace {

void DrawArrow(Surface *surface, const PRectangle &rc, bool upArrow, ColourRGBA colourBG, ColourRGBA colourUnSel) {
	surface->FillRectangle(rc, colourBG);
	const PRectangle rcClientInner = Clamp(rc.Inset(1), Edge::right, rc.right - 2);
	surface->FillRectangle(rcClientInner, colourUnSel);

	const XYPOSITION width = std::floor(rcClientInner.Width());
	const XYPOSITION halfWidth = std::floor(width / 2) - 1;
	const XYPOSITION quarterWidth = std::floor(halfWidth / 2);
	const XYPOSITION centreX = rcClientInner.left + width / 2;
	const XYPOSITION centreY = std::floor((rcClientInner.top + rcClientInner.bottom) / 2);

	constexpr XYPOSITION pixelMove = 0.0f;
	if (upArrow) {      // Up arrow
		const Point pts[] = {
			Point(centreX - halfWidth + pixelMove, centreY + quarterWidth + 0.5f),
			Point(centreX + halfWidth + pixelMove, centreY + quarterWidth + 0.5f),
			Point(centreX + pixelMove, centreY - halfWidth + quarterWidth + 0.5f),
		};
		surface->Polygon(pts, std::size(pts), FillStroke(colourBG));
	} else {            // Down arrow
		const Point pts[] = {
			Point(centreX - halfWidth + pixelMove, centreY - quarterWidth + 0.5f),
			Point(centreX + halfWidth + pixelMove, centreY - quarterWidth + 0.5f),
			Point(centreX + pixelMove, centreY + halfWidth - quarterWidth + 0.5f),
		};
		surface->Polygon(pts, std::size(pts), FillStroke(colourBG));
	}
}

}

int CallTip::PaintContents(Surface *surface, bool draw) {
	const CallTipLayout layout{
		highlight.start,
		highlight.end,
		insetX,
		widthArrow,
		tabSize,
		lineHeight,
		surface->Ascent(font.get()),
		surface->InternalLeading(font.get()),
		surface->Descent(font.get()),
	};
	struct Context {
		CallTip &tip;
		Surface *surface;
		std::exception_ptr failure;
	} context{*this, surface, {}};
	constexpr CallTipPaint paint{
		[](void *state, const char *text, size_t length, double *width) noexcept {
			auto &drawing = *static_cast<Context *>(state);
			return GuardEngineCallback(drawing.failure, false, [&] {
				*width = drawing.surface->WidthText(drawing.tip.font.get(), {text, length});
				return true;
			});
		},
		[](void *state, const CallTipSegment *segment, const char *text, size_t length, bool selected) noexcept {
			auto &drawing = *static_cast<Context *>(state);
			const PRectangle rect(segment->startX, segment->top, segment->endX, segment->bottom);
			return GuardEngineCallback(drawing.failure, false, [&] {
				drawing.surface->DrawTextTransparent(rect, drawing.tip.font.get(), segment->baseline,
					{text, length}, selected ? drawing.tip.colourSel : drawing.tip.colourUnSel);
				return true;
			});
		},
		[](void *state, const CallTipSegment *segment, bool up, bool drawArrow) noexcept {
			auto &drawing = *static_cast<Context *>(state);
			const PRectangle rect(segment->startX, segment->top, segment->endX, segment->bottom);
			return GuardEngineCallback(drawing.failure, false, [&] {
				if (drawArrow)
					DrawArrow(drawing.surface, rect, up, drawing.tip.colourBG, drawing.tip.colourUnSel);
				drawing.tip.offsetMain = segment->endX;
				(up ? drawing.tip.rectUp : drawing.tip.rectDown) = rect;
				return true;
			});
		},
	};
	const int width = notex_call_tip_layout(val.data(), val.size(), &layout, &context, &paint, draw);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return width;
}

void CallTip::PaintCT(Surface *surfaceWindow) {
	if (val.empty())
		return;
	const PRectangle rcClientPos = wCallTip.GetClientPosition();
	const PRectangle rcClientSize(0.0f, 0.0f, rcClientPos.right - rcClientPos.left,
	                        rcClientPos.bottom - rcClientPos.top);
	const PRectangle rcClient(1.0f, 1.0f, rcClientSize.right - 1, rcClientSize.bottom - 1);

	surfaceWindow->FillRectangle(rcClient, colourBG);

	offsetMain = insetX;    // initial alignment assuming no arrows
	PaintContents(surfaceWindow, true);

#if !defined(__APPLE__) && !PLAT_CURSES
	// OSX doesn't put borders on "help tags"
	// Draw a raised border around the edges of the window
	constexpr XYPOSITION border = 1.0f;
	surfaceWindow->FillRectangle(Side(rcClientSize, Edge::left, border), colourLight);
	surfaceWindow->FillRectangle(Side(rcClientSize, Edge::right, border), colourShade);
	surfaceWindow->FillRectangle(Side(rcClientSize, Edge::bottom, border), colourShade);
	surfaceWindow->FillRectangle(Side(rcClientSize, Edge::top, border), colourLight);
#endif
}

void CallTip::MouseClick(Point pt) noexcept {
	clickPlace = 0;
	if (rectUp.Contains(pt))
		clickPlace = 1;
	if (rectDown.Contains(pt))
		clickPlace = 2;
}

PRectangle CallTip::CallTipStart(Sci::Position pos, Point pt, int textHeight, const char *defn,
                                 int codePage_, Surface *surfaceMeasure, const std::shared_ptr<Font> &font_) {
	clickPlace = 0;
	val = defn;
	codePage = codePage_;
	highlight = Chunk();
	inCallTipMode = true;
	posStartCallTip = pos;
	font = font_;
	rectUp = PRectangle(0,0,0,0);
	rectDown = PRectangle(0,0,0,0);
	offsetMain = insetX;            // changed to right edge of any arrows
	lineHeight = static_cast<int>(std::lround(surfaceMeasure->Height(font.get())));
#if !PLAT_CURSES
	widthArrow = lineHeight * 9 / 10;
#endif
	const int width = PaintContents(surfaceMeasure, false) + insetX;

	// The returned
	// rectangle is aligned to the right edge of the last arrow encountered in
	// the tip text, else to the tip text left edge.
	const int height = notex_call_tip_height(val.data(), val.size(), lineHeight,
		static_cast<int>(surfaceMeasure->InternalLeading(font.get())), borderHeight);
	if (above) {
		return PRectangle(pt.x - offsetMain, pt.y - verticalOffset - height, pt.x + width - offsetMain, pt.y - verticalOffset);
	} else {
		return PRectangle(pt.x - offsetMain, pt.y + verticalOffset + textHeight, pt.x + width - offsetMain, pt.y + verticalOffset + textHeight + height);
	}
}

void CallTip::CallTipCancel() noexcept {
	inCallTipMode = false;
	if (wCallTip.Created()) {
		wCallTip.Destroy();
	}
}

void CallTip::SetHighlight(size_t start, size_t end) {
	// Avoid flashing by checking something has really changed
	if ((start != highlight.start) || (end != highlight.end)) {
		highlight.start = start;
		highlight.end = (end > start) ? end : start;
		if (wCallTip.Created()) {
			wCallTip.InvalidateAll();
		}
	}
}

// Set the tab size (sizes > 0 enable the use of tabs). This also enables the
// use of the StyleCallTip.
void CallTip::SetTabSize(int tabSz) noexcept {
	tabSize = tabSz;
	useStyleCallTip = true;
}

// Set the calltip position, below the text by default or if above is false
// else above the text.
void CallTip::SetPosition(bool aboveText) noexcept {
	above = aboveText;
}

bool CallTip::UseStyleCallTip() const noexcept {
	return useStyleCallTip;
}

// It might be better to have two access functions for this and to use
// them for all settings of colours.
void CallTip::SetForeBack(ColourRGBA fore, ColourRGBA back) noexcept {
	colourBG = back;
	colourUnSel = fore;
}
