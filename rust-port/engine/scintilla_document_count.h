// Count an aligned Scintilla document range without moving its text gap.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

#pragma once

#include <algorithm>
#include <array>
#include <cstddef>

#include "Position.h"

namespace NotexDocumentCount {

struct Counts {
	size_t consumed;
	size_t characters;
	size_t utf16;
};

extern "C" Counts notex_document_count(int page, const char *bytes, size_t available, size_t limit) noexcept;

template <typename Buffer>
Sci::Position Count(const Buffer &buffer, int page, Sci::Position start, Sci::Position end,
	Sci::Position length, bool utf16) noexcept {
	if (start >= end)
		return 0;
	if (!page)
		return end - start;
	constexpr Sci::Position chunkSize = 4096;
	constexpr Sci::Position lookahead = 3;
	std::array<char, chunkSize + lookahead> bytes;
	Sci::Position count = 0;
	while (start < end) {
		const Sci::Position limit = std::min(end - start, chunkSize);
		const Sci::Position available = std::min(length - start, limit + lookahead);
		buffer.GetCharRange(bytes.data(), start, available);
		const auto result = notex_document_count(page, bytes.data(), available, limit);
		start += static_cast<Sci::Position>(result.consumed);
		count += static_cast<Sci::Position>(utf16 ? result.utf16 : result.characters);
	}
	return count;
}

}
