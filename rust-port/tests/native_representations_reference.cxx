// Compare Rust default and custom byte representations with the original.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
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

namespace NotexReferenceScintilla::Internal {
bool IsDBCSValidSingleByte(int codePage, int ch) noexcept;
}

namespace Reference {
namespace Scintilla::Internal {

using ::Scintilla::RepresentationAppearance;
using ::Scintilla::Internal::ColourRGBA;
using ::Scintilla::Internal::MapRepresentation;
using ::Scintilla::Internal::Representation;
using ::Scintilla::CpUtf8;
using ::NotexReferenceScintilla::Internal::IsDBCSValidSingleByte;

class SpecialRepresentations {
	MapRepresentation mapReprs;
	unsigned short startByteHasReprs[256] {};
	unsigned int maxKey = 0;
	bool crlf = false;
public:
	void SetRepresentation(std::string_view charBytes, std::string_view value);
	void SetRepresentationAppearance(std::string_view charBytes, RepresentationAppearance appearance);
	void SetRepresentationColour(std::string_view charBytes, ColourRGBA colour);
	void ClearRepresentation(std::string_view charBytes);
	const Representation *GetRepresentation(std::string_view charBytes) const;
	const Representation *RepresentationFromCharacter(std::string_view charBytes) const;
	bool ContainsCrLf() const noexcept { return crlf; }
	bool MayContain(unsigned char byte) const noexcept { return startByteHasReprs[byte] != 0; }
	void Clear();
	void SetDefaultRepresentations(int codePage);
};

}

using namespace Scintilla::Internal;
#include "notex_reference_representations.inc"
}

#ifdef NOTEX_REPRESENTATION_STANDALONE
using namespace Scintilla;
using namespace Scintilla::Internal;
#include "notex_current_representations.inc"
#endif

namespace {

namespace Port = Scintilla::Internal;
namespace Original = Reference::Scintilla::Internal;

bool Same(const Port::SpecialRepresentations &port, const Original::SpecialRepresentations &original,
	std::string_view key) {
	const auto a = port.RepresentationFromCharacter(key);
	const auto b = original.RepresentationFromCharacter(key);
	if (!a || !b)
		return a == b;
	return a->stringRep == b->stringRep && a->appearance == b->appearance && a->colour == b->colour;
}

bool Compare() {
	using namespace std::literals;
	for (int byte = 0; byte <= 255; ++byte) {
		char a[4];
		char b[4];
		Port::Hexits(a, byte);
		Original::Hexits(b, byte);
		if (std::memcmp(a, b, sizeof a) != 0 ||
			std::strcmp(Port::ControlCharacterString(static_cast<unsigned char>(byte)),
				Original::ControlCharacterString(static_cast<unsigned char>(byte))) != 0)
			return false;
	}
	const std::string_view keys[] = {""sv, "\0"sv, "A", "\0A"sv, "\0\0A"sv, "\r\n", "\xce\xbb",
		"\xf0\x9f\x91\x8b", "abcd", "abcde", "\xff\xff\xff\xff"};
	for (int page : {0, 65001, 932, 936, 949, 950, 1361, 1252, -1}) {
		Port::SpecialRepresentations port;
		Original::SpecialRepresentations original;
		port.SetDefaultRepresentations(page);
		original.SetDefaultRepresentations(page);
		for (int byte = 0; byte <= 255; ++byte) {
			const char key[]{static_cast<char>(byte)};
			if (!Same(port, original, {key, 1}) || port.MayContain(static_cast<unsigned char>(byte)) !=
				original.MayContain(static_cast<unsigned char>(byte))) {
				std::fprintf(stderr, "Default representation page %d, byte %d\n", page, byte);
				return false;
			}
		}
		for (int byte = 0x80; byte < 0xa0; ++byte) {
			const char key[]{'\xc2', static_cast<char>(byte)};
			if (!Same(port, original, {key, 2}))
				return false;
		}
		if (!Same(port, original, "\xe2\x80\xa8") || !Same(port, original, "\xe2\x80\xa9"))
			return false;
		for (auto key : keys) {
			for (size_t length : {0, 15, 200, 201}) {
				const std::string value(length, 'Q');
				port.SetRepresentation(key, value);
				original.SetRepresentation(key, value);
				if (!Same(port, original, key))
					return false;
			}
			port.SetRepresentationAppearance(key, Scintilla::RepresentationAppearance::Plain);
			original.SetRepresentationAppearance(key, Scintilla::RepresentationAppearance::Plain);
			port.SetRepresentationColour(key, Port::ColourRGBA(0x12345678));
			original.SetRepresentationColour(key, Port::ColourRGBA(0x12345678));
			if (!Same(port, original, key) || port.ContainsCrLf() != original.ContainsCrLf())
				return false;
		}
		for (auto key : keys) {
			port.ClearRepresentation(key);
			original.ClearRepresentation(key);
			if (!Same(port, original, key) || port.ContainsCrLf() != original.ContainsCrLf())
				return false;
		}
		port.SetDefaultRepresentations(page);
		original.SetDefaultRepresentations(page);
		for (auto key : keys) {
			if (!Same(port, original, key))
				return false;
		}
	}
	return true;
}

}

extern "C" bool notex_compare_representations_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}

