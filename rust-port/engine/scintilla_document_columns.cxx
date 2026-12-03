// Native line metadata for Scintilla's Rust column calculations.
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

#include "scintilla_document_columns.h"

namespace Scintilla::Internal {

Sci::Position Document::GetColumn(Sci::Position position) const noexcept {
	const Sci::Position start = cb.LineStart(SciLineFromPosition(position));
	const Sci::Position length = LengthNoExcept();
	return NotexDocumentColumns::ScanLine(cb, dbcsCodePage, start, std::min(position, length),
		length, tabInChars, Sci::invalidPosition);
}

Sci::Position Document::FindColumn(Sci::Line line, Sci::Position column) const noexcept {
	const Sci::Position start = cb.LineStart(line);
	return NotexDocumentColumns::ScanLine(cb, dbcsCodePage, start, cb.LineEnd(line),
		LengthNoExcept(), tabInChars, std::max<Sci::Position>(0, column));
}

}
