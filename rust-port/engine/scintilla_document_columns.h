// Scintilla column scans read the native text buffer without moving its gap.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

#pragma once

#include <algorithm>
#include <array>
#include <cstddef>

#include "Position.h"

namespace NotexDocumentColumns {

struct Scan {
	size_t consumed;
	Sci::Position column;
};

extern "C" Scan notex_document_columns(int page, const char *bytes, size_t available, size_t limit,
	size_t remaining, Sci::Position column, Sci::Position tabSize, Sci::Position goal) noexcept;

template <typename Buffer>
Sci::Position ScanLine(const Buffer &buffer, int page, Sci::Position start, Sci::Position end,
	Sci::Position length, Sci::Position tabSize, Sci::Position goal) noexcept {
	const bool measuring = goal == Sci::invalidPosition;
	Sci::Position column = 0;
	constexpr Sci::Position chunkSize = 4096;
	constexpr Sci::Position lookahead = 3;
	std::array<char, chunkSize + lookahead> bytes;
	while (start < end && (measuring || column < goal)) {
		const Sci::Position remaining = end - start;
		const Sci::Position limit = std::min(remaining, chunkSize);
		const Sci::Position available = std::min(length - start, limit + lookahead);
		buffer.GetCharRange(bytes.data(), start, available);
		const auto scanned = notex_document_columns(page, bytes.data(), available, limit,
			remaining, column, tabSize, goal);
		start += static_cast<Sci::Position>(scanned.consumed);
		column = scanned.column;
		if (scanned.consumed < static_cast<size_t>(limit))
			break;
	}
	return measuring ? column : start;
}

}
