// Compare double-byte encoding rules and native FoldMap lookup behavior.

#include <algorithm>
#include <array>
#include <cstdint>
#include <limits>

#include "DBCS.h"
#undef DBCS_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Classifications() {
	for (const int page : {0, 1252, 931, 932, 933, 935, 936, 937, 948, 949, 950, 951, 1360, 1361, 1362,
		65001, std::numeric_limits<int>::min(), std::numeric_limits<int>::max()}) {
		for (int byte = 0; byte < 256; ++byte) {
			const char ch = static_cast<char>(byte);
			if (Port::DBCSIsLeadByte(page, ch) != Original::DBCSIsLeadByte(page, ch) ||
			    Port::DBCSIsTrailByte(page, ch) != Original::DBCSIsTrailByte(page, ch))
				return false;
		}
		for (int byte = -256; byte < 512; ++byte) {
			if (Port::IsDBCSValidSingleByte(page, byte) != Original::IsDBCSValidSingleByte(page, byte))
				return false;
		}
	}
	return Port::IsDBCSValidSingleByte(932, std::numeric_limits<int>::max()) ==
	       Original::IsDBCSValidSingleByte(932, std::numeric_limits<int>::max());
}

template <typename Map>
bool IsEmpty(const Map &map) {
	return std::all_of(map.begin(), map.end(), [](const auto &pair) {
		return pair.chars[0] == 0 && pair.chars[1] == 0;
	});
}

bool Maps() {
	constexpr int page = 70001;
	if (Port::DBCSGetFoldMap(page) || Original::DBCSGetFoldMap(page))
		return false;
	constexpr auto index = Port::DBCSIndex(static_cast<char>(0x81), '@');
	auto *port = Port::DBCSCreateFoldMap(page);
	auto *original = Original::DBCSCreateFoldMap(page);
	if (!IsEmpty(*port) || !IsEmpty(*original) ||
	    Port::DBCSGetFoldMap(page) != port || Original::DBCSGetFoldMap(page) != original)
		return false;
	(*port)[index] = {'P', 'Q'};
	(*original)[index] = {'P', 'Q'};
	auto *duplicatePort = Port::DBCSCreateFoldMap(page);
	auto *duplicateOriginal = Original::DBCSCreateFoldMap(page);
	if (!IsEmpty(*duplicatePort) || !IsEmpty(*duplicateOriginal))
		return false;
	(*duplicatePort)[index] = {'x', 'y'};
	(*duplicateOriginal)[index] = {'x', 'y'};
	for (int extra = 0; extra < 32; ++extra) {
		const int codePage = page + 1 + extra;
		auto *extraPort = Port::DBCSCreateFoldMap(codePage);
		auto *extraOriginal = Original::DBCSCreateFoldMap(codePage);
		if (Port::DBCSGetFoldMap(codePage) != extraPort ||
		    Original::DBCSGetFoldMap(codePage) != extraOriginal)
			return false;
	}
	// The original registry can move its values on growth. The port's earlier
	// maps stay at the address retained by each native DBCS case folder.
	const auto *currentPort = Port::DBCSGetFoldMap(page);
	const auto *currentOriginal = Original::DBCSGetFoldMap(page);
	return currentPort == port && currentPort && currentOriginal &&
	       (*currentPort)[index].chars[0] == (*currentOriginal)[index].chars[0] &&
	       (*currentPort)[index].chars[1] == (*currentOriginal)[index].chars[1] &&
	       (*duplicatePort)[index].chars[0] == 'x' && (*duplicatePort)[index].chars[1] == 'y';
}

}

extern "C" bool notex_compare_dbcs_reference() noexcept {
	try {
		return Classifications() && Maps();
	} catch (...) {
		return false;
	}
}
