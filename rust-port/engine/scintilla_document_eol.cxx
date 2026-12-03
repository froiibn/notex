// Keep the native Scintilla string ABI for Rust clipboard line-end conversion.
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

extern "C" size_t notex_document_transform_eol(const char *input, size_t length, int mode, char *output) noexcept;

}

std::string Document::TransformLineEnds(std::string_view text, EndOfLine mode) {
	const int nativeMode = static_cast<int>(mode);
	const size_t length = notex_document_transform_eol(text.data(), text.size(), nativeMode, nullptr);
	std::string result(length, '\0');
	if (length)
		notex_document_transform_eol(text.data(), text.size(), nativeMode, result.data());
	return result;
}

std::string Document::TransformLineEnds(const char *text, size_t length, EndOfLine mode) {
	return TransformLineEnds(std::string_view(text, length), mode);
}

}
