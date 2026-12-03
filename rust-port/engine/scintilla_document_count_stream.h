// Native typed storage boundary for the Rust document counting stream.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.
#pragma once
#include <cstddef>
#include "Position.h"

namespace NotexDocumentCount {
extern "C" Sci::Position notex_document_count_stream(const void *, int, Sci::Position, Sci::Position,
	Sci::Position, bool, void (*)(const void *, char *, Sci::Position, Sci::Position) noexcept) noexcept;

template <typename Buffer>
Sci::Position Count(const Buffer &buffer, int page, Sci::Position start, Sci::Position end,
	Sci::Position length, bool utf16) noexcept {
	const auto read = +[](const void *context, char *destination, Sci::Position position, Sci::Position available) noexcept {
		static_cast<const Buffer *>(context)->GetCharRange(destination, position, available);
	};
	return notex_document_count_stream(&buffer, page, start, end, length, utf16, read);
}
}
