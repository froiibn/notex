// Native Document byte reads and ASCII fast paths for Rust multibyte decoding.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <array>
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
#include "UniConversion.h"

namespace Scintilla::Internal {
namespace {

struct DecodedCharacter {
	uint32_t value;
	uint32_t width;
};

extern "C" DecodedCharacter notex_document_decode(int page, const unsigned char *bytes,
	size_t length, bool singletonInvalid) noexcept;

DecodedCharacter DecodeMultibyte(const CellBuffer &buffer, Sci::Position position, unsigned char lead,
	int page, bool singletonInvalid) noexcept {
	const size_t width = page == CpUtf8 ? UTF8BytesOfLead[lead] : 2;
	std::array<unsigned char, UTF8MaxBytes> bytes{lead};
	for (size_t offset = 1; offset < width; ++offset)
		bytes[offset] = buffer.UCharAt(position + static_cast<Sci::Position>(offset));
	return notex_document_decode(page, bytes.data(), width, singletonInvalid);
}

}

int Document::LenChar(Sci::Position position) const noexcept {
	if (position < 0 || position >= LengthNoExcept())
		return 1;
	if (IsCrLf(position))
		return 2;
	const unsigned char lead = cb.UCharAt(position);
	if (!dbcsCodePage || UTF8IsAscii(lead))
		return 1;
	return DecodeMultibyte(cb, position, lead, dbcsCodePage, false).width;
}

CharacterExtracted Document::CharacterAfter(Sci::Position position) const noexcept {
	if (position >= LengthNoExcept())
		return {unicodeReplacementChar, 0};
	const unsigned char lead = cb.UCharAt(position);
	if (!dbcsCodePage || UTF8IsAscii(lead))
		return {lead, 1};
	const auto decoded = DecodeMultibyte(cb, position, lead, dbcsCodePage, false);
	return {decoded.value, decoded.width};
}

int SCI_METHOD Document::GetCharacterAndWidth(Sci_Position position, Sci_Position *pWidth) const {
	const unsigned char lead = cb.UCharAt(position);
	const auto decoded = dbcsCodePage && !UTF8IsAscii(lead) ?
		DecodeMultibyte(cb, position, lead, dbcsCodePage, true) : DecodedCharacter{lead, 1};
	if (pWidth)
		*pWidth = decoded.width;
	return static_cast<int>(decoded.value);
}

}
