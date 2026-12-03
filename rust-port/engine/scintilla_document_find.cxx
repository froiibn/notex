// Native split-buffer and word-boundary bridge for Rust's exact search.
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

#include "scintilla_ffi_exceptions.h"

namespace NotexDocumentFind {
namespace {

using Scintilla::Internal::CaseFolder;
using Scintilla::Internal::Document;
using Scintilla::Internal::SplitView;
using WordCheck = int (*)(void *, Sci::Position) noexcept;

extern "C" Sci::Position notex_document_find_exact_forward(const char *left, size_t leftLength,
	const char *right, size_t rightLength, size_t start, size_t limit, const char *pattern,
	size_t patternLength, void *context, WordCheck check) noexcept;
extern "C" Sci::Position notex_document_find_at_boundaries(const char *, size_t, const char *, size_t,
	int, Sci::Position, Sci::Position, Sci::Position, bool, const char *, size_t, void *, WordCheck) noexcept;

struct Context {
	const Document &document;
	bool word;
	bool wordStart;
	Sci::Position length;
	std::exception_ptr failure;
};

int Accept(void *opaque, Sci::Position candidate) noexcept {
	auto &context = *static_cast<Context *>(opaque);
	return GuardEngineCallback(context.failure, -1, [&]() {
		return static_cast<int>(context.document.MatchesWordOptions(context.word,
			context.wordStart, candidate, context.length));
	});
}

struct FoldedMatch {
	Sci::Position position;
	Sci::Position length;
};
using Fold = size_t (*)(void *, char *, size_t, const char *, size_t) noexcept;
using FoldedWordCheck = int (*)(void *, Sci::Position, Sci::Position) noexcept;

extern "C" FoldedMatch notex_document_find_folded_utf8(const char *, size_t, const char *, size_t,
	Sci::Position, Sci::Position, Sci::Position, bool, const char *, size_t, size_t, void *, Fold, FoldedWordCheck) noexcept;

extern "C" FoldedMatch notex_document_find_folded_legacy(const char *, size_t, const char *, size_t,
	int, Sci::Position, Sci::Position, Sci::Position, bool, const char *, size_t, size_t, void *, Fold, FoldedWordCheck) noexcept;

struct FoldedContext {
	CaseFolder &folder;
	const Document &document;
	bool word;
	bool wordStart;
	std::exception_ptr failure;
};

size_t FoldCandidate(void *opaque, char *output, size_t capacity, const char *input, size_t length) noexcept {
	auto &context = *static_cast<FoldedContext *>(opaque);
	return GuardEngineCallback(context.failure, static_cast<size_t>(-1), [&]() {
		return context.folder.Fold(output, capacity, input, length);
	});
}

int AcceptFolded(void *opaque, Sci::Position position, Sci::Position length) noexcept {
	auto &context = *static_cast<FoldedContext *>(opaque);
	return GuardEngineCallback(context.failure, -1, [&]() {
		return static_cast<int>(context.document.MatchesWordOptions(context.word, context.wordStart, position, length));
	});
}

}

Sci::Position Forward(const SplitView &view, Sci::Position start, Sci::Position limit,
	std::string_view pattern, const Document &document, bool word, bool wordStart) {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	Context context{document, word, wordStart, static_cast<Sci::Position>(pattern.size()), {}};
	const auto found = notex_document_find_exact_forward(view.segment1, view.length1, right, rightLength,
		start, limit, pattern.data(), pattern.size(), &context, word || wordStart ? Accept : nullptr);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return found;
}

Sci::Position AtBoundaries(const SplitView &view, int page, Sci::Position position, Sci::Position end,
	Sci::Position limit, bool forward, std::string_view pattern, const Document &document, bool word, bool wordStart) {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	Context context{document, word, wordStart, static_cast<Sci::Position>(pattern.size()), {}};
	const auto found = notex_document_find_at_boundaries(view.segment1, view.length1, right, rightLength,
		page, position, end, limit, forward, pattern.data(), pattern.size(), &context, word || wordStart ? Accept : nullptr);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return found;
}
Sci::Position FoldedUtf8(const SplitView &view, Sci::Position position, Sci::Position end,
	Sci::Position limit, bool forward, std::string_view pattern, size_t patternLength,
	CaseFolder &folder, const Document &document, bool word, bool wordStart, Sci::Position &matchLength) {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	FoldedContext context{folder, document, word, wordStart, {}};
	const auto found = notex_document_find_folded_utf8(view.segment1, view.length1, right, rightLength,
		position, end, limit, forward, pattern.data(), patternLength, pattern.size(),
		&context, FoldCandidate, word || wordStart ? AcceptFolded : nullptr);
	if (context.failure)
		std::rethrow_exception(context.failure);
	if (found.position != Sci::invalidPosition)
		matchLength = found.length;
	return found.position;
}


Sci::Position FoldedLegacy(const SplitView &view, int page, Sci::Position position, Sci::Position end,
	Sci::Position limit, bool forward, std::string_view pattern, size_t patternLength,
	CaseFolder &folder, const Document &document, bool word, bool wordStart, Sci::Position &matchLength) {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	FoldedContext context{folder, document, word, wordStart, {}};
	const auto found = notex_document_find_folded_legacy(view.segment1, view.length1, right, rightLength,
		page, position, end, limit, forward, pattern.data(), patternLength, pattern.size(),
		&context, FoldCandidate, word || wordStart ? AcceptFolded : nullptr);
	if (context.failure)
		std::rethrow_exception(context.failure);
	if (found.position != Sci::invalidPosition)
		matchLength = found.length;
	return found.position;
}

}
