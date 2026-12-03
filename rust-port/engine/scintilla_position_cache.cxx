// Native Scintilla Surface and IPositionCache ABI for Rust width caching.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <functional>
#include <map>
#include <memory>
#include <new>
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

#include "scintilla_position_cache_ffi.h"

namespace Scintilla::Internal {

namespace {

class RustPositionCache final : public IPositionCache {
	std::unique_ptr<NotexPositionCache, decltype(&notex_position_cache_destroy)> cache{
		notex_position_cache_create(positionCacheDefaultSize), notex_position_cache_destroy};

public:
	void Clear() noexcept override {
		notex_position_cache_clear(cache.get());
	}

	void SetSize(size_t size) override {
		const int result = notex_position_cache_resize(cache.get(), size);
		if (result == 1)
			throw std::length_error("position cache capacity");
		if (result == 2)
			throw std::bad_alloc();
	}

	size_t GetSize() const noexcept override {
		return notex_position_cache_size(cache.get());
	}

	void MeasureWidths(Surface *surface, const ViewStyle &vstyle, unsigned int styleNumber,
		bool unicode, std::string_view text, XYPOSITION *positions, bool) override {
		const Style &style = vstyle.styles[styleNumber];
		const PositionCacheRequest request{
			text.data(), text.size(), positions, styleNumber, unicode,
			style.monospaceASCII, style.monospaceCharacterWidth,
		};
		struct Context {
			Surface *surface;
			const Font *font;
			std::exception_ptr failure;
		} context{surface, style.font.get(), {}};
		const PositionCacheOperations ops{
			[](const char *bytes, size_t length, unsigned int id, bool utf8) noexcept {
				return std::hash<std::string_view>{}({bytes, length}) ^
					(std::hash<unsigned int>{}(id) << 1) ^ static_cast<size_t>(utf8);
			},
			[](void *state, const PositionCacheRequest *input) noexcept {
				auto &measure = *static_cast<Context *>(state);
				const std::string_view textView(input->text, input->length);
				try {
					if (input->unicode)
						measure.surface->MeasureWidthsUTF8(measure.font, textView, input->positions);
					else
						measure.surface->MeasureWidths(measure.font, textView, input->positions);
					return true;
				} catch (...) {
					measure.failure = std::current_exception();
					return false;
				}
			},
		};
		notex_position_cache_measure(cache.get(), &request, &context, &ops);
		if (context.failure)
			std::rethrow_exception(context.failure);
	}
};

}

std::unique_ptr<IPositionCache> CreatePositionCache() {
	return std::make_unique<RustPositionCache>();
}

}
