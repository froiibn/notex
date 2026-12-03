// Native FoldMap lifetime and C++ ABI for Rust double-byte code-page rules.
// Copyright 2017 by Neil Hodgson. See ../../scintilla/License.txt.

#include <array>
#include <cstdint>
#include <memory>
#include <new>

#include "DBCS.h"

extern "C" {
bool notex_scintilla_dbcs_lead(int page, unsigned char byte) noexcept;
bool notex_scintilla_dbcs_trail(int page, unsigned char byte) noexcept;
bool notex_scintilla_dbcs_single(int page, int byte) noexcept;
void *notex_scintilla_dbcs_registry() noexcept;
void notex_scintilla_dbcs_release(void *registry, void (*release)(void *)) noexcept;
bool notex_scintilla_dbcs_register(const void *registry, int page, void *map) noexcept;
const void *notex_scintilla_dbcs_lookup(const void *registry, int page) noexcept;
}

namespace Scintilla::Internal {

namespace {

extern "C" void ReleaseFoldMap(void *map) {
	delete static_cast<FoldMap *>(map);
}

struct FoldRegistry {
	void *const native = notex_scintilla_dbcs_registry();
	~FoldRegistry() { notex_scintilla_dbcs_release(native, ReleaseFoldMap); }
};

void *Registry() {
	static const FoldRegistry registry;
	return registry.native;
}

}

bool DBCSIsLeadByte(int page, char byte) noexcept {
	return notex_scintilla_dbcs_lead(page, static_cast<unsigned char>(byte));
}

bool DBCSIsTrailByte(int page, char byte) noexcept {
	return notex_scintilla_dbcs_trail(page, static_cast<unsigned char>(byte));
}

bool IsDBCSValidSingleByte(int page, int byte) noexcept {
	return notex_scintilla_dbcs_single(page, byte);
}

FoldMap *DBCSCreateFoldMap(int page) {
	// Existing CaseFolderDBCS objects retain this address across code-page changes.
	auto map = std::make_unique<FoldMap>();
	if (!notex_scintilla_dbcs_register(Registry(), page, map.get()))
		throw std::bad_alloc();
	return map.release();
}

const FoldMap *DBCSGetFoldMap(int page) {
	return static_cast<const FoldMap *>(notex_scintilla_dbcs_lookup(Registry(), page));
}

}
