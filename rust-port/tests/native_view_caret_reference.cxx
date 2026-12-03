// Compare Scintilla's original and migrated caret rendering decisions.

#include <climits>
#include <cstdio>
#include <initializer_list>

#include "ScintillaTypes.h"

namespace NotexViewCaretReference {

using namespace Scintilla;

struct Policy {
	struct { CaretStyle style; int width; } caret;
	enum class CaretShape { invisible, line, block, bar };
	explicit Policy(int style, int width) : caret{static_cast<CaretStyle>(style), width} {}
};

namespace Original {

struct ViewStyle : Policy {
	using Policy::Policy;
	bool IsBlockCaretStyle() const noexcept;
	bool IsCaretVisible(bool isMainSelection) const noexcept;
	bool DrawCaretInsideSelection(bool inOverstrike, bool imeCaretBlockOverride) const noexcept;
	CaretShape CaretShapeForMode(bool inOverstrike, bool isMainSelection) const noexcept;
};

#include "notex_reference_view_caret.inc"

}

namespace Ported {

struct ViewStyle : Policy {
	using Policy::Policy;
	bool IsBlockCaretStyle() const noexcept;
	bool IsCaretVisible(bool isMainSelection) const noexcept;
	bool DrawCaretInsideSelection(bool inOverstrike, bool imeCaretBlockOverride) const noexcept;
	CaretShape CaretShapeForMode(bool inOverstrike, bool isMainSelection) const noexcept;
};

#include "notex_view_caret_adapter.inc"

}

bool CompareStyle(int style) {
	for (const int width : {INT_MIN, -3, -1, 0, 1, 2, 3, INT_MAX}) {
		const Original::ViewStyle original(style, width);
		const Ported::ViewStyle migrated(style, width);
		for (int mode = 0; mode < 8; ++mode) {
			const bool main = mode & 1;
			const bool overstrike = mode & 2;
			const bool ime = mode & 4;
			if (original.IsBlockCaretStyle() != migrated.IsBlockCaretStyle() ||
				original.IsCaretVisible(main) != migrated.IsCaretVisible(main) ||
				original.DrawCaretInsideSelection(overstrike, ime) != migrated.DrawCaretInsideSelection(overstrike, ime) ||
				original.CaretShapeForMode(overstrike, main) != migrated.CaretShapeForMode(overstrike, main)) {
				std::fprintf(stderr, "Caret policy differed on style=%#x width=%d mode=%d\n", style, width, mode);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_view_caret_reference() {
	for (int style = 0; style < 1024; ++style) {
		if (!NotexViewCaretReference::CompareStyle(style))
			return false;
	}
	for (const int style : {INT_MIN, INT_MIN + 2, INT_MAX, INT_MAX - 1, -1, -2, -16, -17}) {
		if (!NotexViewCaretReference::CompareStyle(style))
			return false;
	}
	return true;
}
