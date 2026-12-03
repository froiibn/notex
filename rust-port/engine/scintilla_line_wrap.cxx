// Native Document and LineLayout ABI for the Rust wrap policy.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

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
#include "Selection.h"
#include "PositionCache.h"
#include "scintilla_ffi_exceptions.h"
#include "scintilla_line_wrap_ffi.h"

namespace Scintilla::Internal {

void LineLayout::WrapLine(const Document *document, Sci::Position lineStart, Wrap mode, XYPOSITION width) {
	static_assert(static_cast<int>(Wrap::Char) == 2 && static_cast<int>(Wrap::WhiteSpace) == 3);
	struct Context {
		LineLayout &layout;
		const Document *document;
		Sci::Position lineStart;
		std::exception_ptr failure;
	} context{*this, document, lineStart, {}};
	const LineWrapRequest request{
		reinterpret_cast<const unsigned char *>(chars.get()), styles.get(), numCharsInLine,
		width, wrapIndent, static_cast<int>(mode), document->dbcsCodePage == CpUtf8,
	};
	constexpr LineWrapOperations operations{
		[](void *state, Sci::Position byte) noexcept {
			return static_cast<Context *>(state)->layout.GetPosition(byte);
		},
		[](void *state, Sci::Position byte, int direction, bool outside) noexcept {
			const auto &line = *static_cast<Context *>(state);
			const auto position = byte + line.lineStart;
			const auto boundary = outside ? line.document->MovePositionOutsideChar(position, direction) :
				line.document->NextPosition(position, direction);
			return boundary - line.lineStart;
		},
		[](void *state, Sci::Position start, Sci::Position length) noexcept {
			const auto &line = *static_cast<Context *>(state);
			std::string_view prefix(line.layout.chars.get() + start, length);
			return DiscardLastCombinedCharacter(prefix) ? static_cast<Sci::Position>(prefix.size()) : length;
		},
		[](void *state, Sci::Position start) noexcept {
			auto &line = *static_cast<Context *>(state);
			return GuardEngineCallback(line.failure, false, [&] {
				line.layout.AddLineStart(start);
				return true;
			});
		},
	};
	lines = 0;
	if (!notex_line_wrap(&request, &context, &operations))
		std::rethrow_exception(context.failure);
	lines++;
}

}
