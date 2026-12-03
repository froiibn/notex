// Native split-buffer ABI for Rust minimal replacement trimming.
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

struct Trim {
	size_t prefix;
	size_t suffix;
};

extern "C" Trim notex_document_trim_replacement(const char *left, size_t leftLength,
	const char *right, size_t rightLength, const char *replacement, size_t replacementLength,
	Sci::Position start, Sci::Position end) noexcept;

}

void Document::TrimReplacement(std::string_view &text, Range &range) const noexcept {
	if (text.empty() || range.Empty())
		return;
	const SplitView view = cb.AllView();
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	const Trim trimmed = notex_document_trim_replacement(view.segment1, view.length1,
		right, rightLength, text.data(), text.size(), range.start, range.end);
	text.remove_prefix(trimmed.prefix);
	text.remove_suffix(trimmed.suffix);
	range.start += static_cast<Sci::Position>(trimmed.prefix);
	range.end -= static_cast<Sci::Position>(trimmed.suffix);
}

}
