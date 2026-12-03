// Native Document and string-view ABI for Rust segmentation.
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

namespace Scintilla::Internal {
namespace {

extern "C" {
size_t notex_document_discard_combined(const char *text, size_t length) noexcept;
size_t notex_document_safe_segment(const char *text, size_t length, int codePage) noexcept;
}

}

bool DiscardLastCombinedCharacter(std::string_view &text) noexcept {
	const size_t retained = notex_document_discard_combined(text.data(), text.size());
	if (retained == static_cast<size_t>(-1))
		return false;
	text.remove_suffix(text.size() - retained);
	return true;
}

size_t Document::SafeSegment(std::string_view text) const noexcept {
	return notex_document_safe_segment(text.data(), text.size(), dbcsCodePage);
}

}
