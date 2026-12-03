// Compare Unicode categories and identifier predicates with vendored Scintilla.

#include <cstdio>
#include <limits>
#include <vector>

#include "CharacterCategoryMap.h"
#undef CHARACTERCATEGORYMAP_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/CharacterCategoryMap.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(int value, const Port::CharacterCategoryMap &port, const Original::CharacterCategoryMap &original) {
	return static_cast<int>(Port::CategoriseCharacter(value)) ==
			static_cast<int>(Original::CategoriseCharacter(value)) &&
	       static_cast<int>(port.CategoryFor(value)) == static_cast<int>(original.CategoryFor(value)) &&
	       Port::IsIdStart(value) == Original::IsIdStart(value) &&
	       Port::IsIdContinue(value) == Original::IsIdContinue(value) &&
	       Port::IsXidStart(value) == Original::IsXidStart(value) &&
	       Port::IsXidContinue(value) == Original::IsXidContinue(value);
}

bool Run() {
	Port::CharacterCategoryMap port;
	Original::CharacterCategoryMap original;
	if (port.Size() != original.Size())
		return false;
	for (int value = -1; value <= 0x110000; ++value) {
		if (!Same(value, port, original)) {
			std::fprintf(stderr, "Unicode category or identifier classification at U+%06X\n", value);
			return false;
		}
	}
	for (int size : {0x110002, 0x10000, 0x800, 257, 256, -1, 0x110000}) {
		original.Optimize(size);
		port.Optimize(size);
		if (port.Size() != original.Size())
			return false;
		for (int value = 0; value <= port.Size(); ++value) {
			if (static_cast<int>(port.CategoryFor(value)) != static_cast<int>(original.CategoryFor(value))) {
				std::fprintf(stderr, "Dense category U+%06X with cache length %d\n", value, size);
				return false;
			}
		}
	}
	return Same(std::numeric_limits<int>::min(), port, original) &&
	       Same(std::numeric_limits<int>::max(), port, original);
}

}

extern "C" bool notex_compare_character_reference() noexcept {
	try {
		return Run();
	} catch (...) {
		return false;
	}
}
