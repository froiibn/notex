// Native map storage for Rust default character representations.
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

namespace Scintilla::Internal {
namespace {

using SetRepresentation = bool (*)(void *, const char *, size_t, const char *, size_t) noexcept;
extern "C" {
const char *notex_representation_control(unsigned char byte) noexcept;
void notex_representation_hex(char *out, int byte) noexcept;
bool notex_representation_defaults(int page, void *context, SetRepresentation set) noexcept;
}

}

const char *ControlCharacterString(unsigned char byte) noexcept {
	return notex_representation_control(byte);
}

void Hexits(char *hexits, int byte) noexcept {
	notex_representation_hex(hexits, byte);
}

void SpecialRepresentations::SetDefaultRepresentations(int page) {
	Clear();
	struct Context {
		SpecialRepresentations &representations;
		std::exception_ptr failure;
	} context{*this, {}};
	const bool complete = notex_representation_defaults(page, &context,
		[](void *state, const char *bytes, size_t length, const char *value, size_t valueLength) noexcept {
			auto &entry = *static_cast<Context *>(state);
			return GuardEngineCallback(entry.failure, false, [&] {
				entry.representations.SetRepresentation({bytes, length}, {value, valueLength});
				return true;
			});
		});
	if (!complete)
		std::rethrow_exception(context.failure);
}

}
