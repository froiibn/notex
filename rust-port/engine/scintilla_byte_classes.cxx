// Preserves Scintilla's byte character classification and folding ABI.
// Copyright 1998-2013 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstddef>
#include <limits>
#include <string>

#include "CharClassify.h"
#include "CharacterType.h"
#include "CaseFolder.h"
#include "CaseConvert.h"

extern "C" {
void notex_scintilla_default_byte_classes(unsigned char *classes, bool includeWord) noexcept;
void notex_scintilla_set_byte_classes(unsigned char *classes, const unsigned char *chars, unsigned char characterClass) noexcept;
int notex_scintilla_get_byte_classes(const unsigned char *classes, unsigned char characterClass, unsigned char *dest) noexcept;
void notex_scintilla_default_byte_folds(char *mapping) noexcept;
void notex_scintilla_set_byte_fold(char *mapping, unsigned char value, unsigned char translation) noexcept;
size_t notex_scintilla_fold_bytes(const char *mapping, char *dest, size_t capacity, const char *source, size_t length) noexcept;
int notex_scintilla_compare_ascii(const char *left, const char *right, size_t length) noexcept;
}

namespace Scintilla::Internal {

static_assert(sizeof(CharacterClass) == sizeof(unsigned char));

CharClassify::CharClassify() : charClass{} {
	SetDefaultCharClasses(true);
}

void CharClassify::SetDefaultCharClasses(bool includeWordClass) {
	notex_scintilla_default_byte_classes(reinterpret_cast<unsigned char *>(charClass), includeWordClass);
}

void CharClassify::SetCharClasses(const unsigned char *chars, CharacterClass characterClass) {
	notex_scintilla_set_byte_classes(reinterpret_cast<unsigned char *>(charClass), chars,
		static_cast<unsigned char>(characterClass));
}

int CharClassify::GetCharsOfClass(CharacterClass characterClass, unsigned char *buffer) const noexcept {
	return notex_scintilla_get_byte_classes(reinterpret_cast<const unsigned char *>(charClass),
		static_cast<unsigned char>(characterClass), buffer);
}

CaseFolderTable::CaseFolderTable() noexcept {
	StandardASCII();
}

size_t CaseFolderTable::Fold(char *folded, size_t sizeFolded, const char *mixed, size_t lenMixed) {
	return notex_scintilla_fold_bytes(mapping, folded, sizeFolded, mixed, lenMixed);
}

void CaseFolderTable::SetTranslation(char ch, char chTranslation) noexcept {
	notex_scintilla_set_byte_fold(mapping, static_cast<unsigned char>(ch), static_cast<unsigned char>(chTranslation));
}

void CaseFolderTable::StandardASCII() noexcept {
	notex_scintilla_default_byte_folds(mapping);
}

CaseFolderUnicode::CaseFolderUnicode() : converter(ConverterFor(CaseConversion::fold)) {}

size_t CaseFolderUnicode::Fold(char *folded, size_t sizeFolded, const char *mixed, size_t lenMixed) {
	if (lenMixed == 1 && sizeFolded > 0)
		return notex_scintilla_fold_bytes(mapping, folded, sizeFolded, mixed, lenMixed);
	return converter->CaseConvertString(folded, sizeFolded, mixed, lenMixed);
}

int CompareCaseInsensitive(const char *left, const char *right) noexcept {
	return notex_scintilla_compare_ascii(left, right, std::numeric_limits<size_t>::max());
}

int CompareNCaseInsensitive(const char *left, const char *right, size_t length) noexcept {
	return notex_scintilla_compare_ascii(left, right, length);
}

}
