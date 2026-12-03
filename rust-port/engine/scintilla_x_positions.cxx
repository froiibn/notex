// Native layout ABI for compact Rust position packing and hit testing.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "ILoader.h"
#include "ILexer.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "CharacterCategoryMap.h"
#include "Position.h"
#include "UniqueString.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "ContractionState.h"
#include "CellBuffer.h"
#include "Indicator.h"
#include "LineMarker.h"
#include "Style.h"
#include "ViewStyle.h"
#include "CharClassify.h"
#include "Decoration.h"
#include "CaseFolder.h"
#include "Document.h"
#include "Selection.h"
#include "PositionCache.h"
#include "scintilla_x_positions_ffi.h"

namespace Scintilla::Internal {
namespace {

XYPOSITION ReadPosition(const void *layout, Sci::Position position) noexcept {
	return static_cast<const LineLayout *>(layout)->GetPosition(position);
}

}

void XPositions::SetPosition(int index, XYPOSITION position) noexcept {
	positions[index] = notex_x_positions_pack(characterWidthMean, index, position);
}

int LineLayout::FindBefore(XYPOSITION x, Range range) const noexcept {
	return notex_x_find_before(x, range.start, range.end, this, ReadPosition);
}

int LineLayout::FindPositionFromX(XYPOSITION x, Range range, bool character) const noexcept {
	return notex_x_find_position(x, range.start, range.end, character, this, ReadPosition);
}

}
