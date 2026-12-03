// Preserves Scintilla's C++ Unicode character category ABI.
// Copyright 2013 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <vector>

#include "CharacterCategoryMap.h"

extern "C" {
unsigned char notex_scintilla_category(int character) noexcept;
bool notex_scintilla_id_start(int character) noexcept;
bool notex_scintilla_id_continue(int character) noexcept;
bool notex_scintilla_xid_start(int character) noexcept;
bool notex_scintilla_xid_continue(int character) noexcept;
void notex_scintilla_category_fill(unsigned char *dest, size_t length) noexcept;
}

namespace Scintilla::Internal {

CharacterCategory CategoriseCharacter(int character) noexcept {
	return static_cast<CharacterCategory>(notex_scintilla_category(character));
}

bool IsIdStart(int character) noexcept {
	return notex_scintilla_id_start(character);
}

bool IsIdContinue(int character) noexcept {
	return notex_scintilla_id_continue(character);
}

bool IsXidStart(int character) noexcept {
	return notex_scintilla_xid_start(character);
}

bool IsXidContinue(int character) noexcept {
	return notex_scintilla_xid_continue(character);
}

CharacterCategoryMap::CharacterCategoryMap() {
	Optimize(256);
}

int CharacterCategoryMap::Size() const noexcept {
	return static_cast<int>(dense.size());
}

void CharacterCategoryMap::Optimize(int countCharacters) {
	dense.resize(std::clamp(countCharacters, 256, 0x110000));
	notex_scintilla_category_fill(dense.data(), dense.size());
}

}
