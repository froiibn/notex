// Native Document boundary handling for Rust document character counting.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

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

#include "scintilla_document_count.h"

namespace Scintilla::Internal {

Sci::Position Document::CountCharacters(Sci::Position start, Sci::Position end) const noexcept {
	return NotexDocumentCount::Count(cb, dbcsCodePage, MovePositionOutsideChar(start, 1, false),
		MovePositionOutsideChar(end, -1, false), LengthNoExcept(), false);
}

Sci::Position Document::CountUTF16(Sci::Position start, Sci::Position end) const noexcept {
	return NotexDocumentCount::Count(cb, dbcsCodePage, MovePositionOutsideChar(start, 1, false),
		MovePositionOutsideChar(end, -1, false), LengthNoExcept(), true);
}

}
