// Independent untouched original implementation; expose only scalar test ABI.
#define Scintilla NotexKeyMapReference
#include "../../scintilla/src/KeyMap.cxx"

extern "C" {
// This oracle is called by C++ only. /EHsc otherwise assumes a C-linkage call
// cannot throw, which would invalidate the allocation-failure comparison.
void *notex_reference_key_map_new() noexcept(false) { return new Scintilla::Internal::KeyMap(); }
void notex_reference_key_map_delete(void *map) { delete static_cast<Scintilla::Internal::KeyMap *>(map); }
size_t notex_reference_key_map_sizeof() { return sizeof(Scintilla::Internal::KeyMap); }
void notex_reference_key_map_assign(void *map, int key, int modifiers, unsigned int message) noexcept(false) {
	static_cast<Scintilla::Internal::KeyMap *>(map)->AssignCmdKey(static_cast<Scintilla::Keys>(key), static_cast<Scintilla::KeyMod>(modifiers), static_cast<Scintilla::Message>(message));
}
unsigned int notex_reference_key_map_find(const void *map, int key, int modifiers) {
	return static_cast<unsigned int>(static_cast<const Scintilla::Internal::KeyMap *>(map)->Find(static_cast<Scintilla::Keys>(key), static_cast<Scintilla::KeyMod>(modifiers)));
}
size_t notex_reference_key_map_count(const void *map) { return static_cast<const Scintilla::Internal::KeyMap *>(map)->GetKeyMap().size(); }
void notex_reference_key_map_entry(const void *map, size_t index, int *key, int *modifiers, unsigned int *message) {
	const auto &view = static_cast<const Scintilla::Internal::KeyMap *>(map)->GetKeyMap();
	auto it = view.begin(); std::advance(it, index);
	*key = static_cast<int>(it->first.key); *modifiers = static_cast<int>(it->first.modifiers); *message = static_cast<unsigned int>(it->second);
}
void notex_reference_key_map_clear(void *map) { static_cast<Scintilla::Internal::KeyMap *>(map)->Clear(); }
}
