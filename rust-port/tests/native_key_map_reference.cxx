#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <map>
#include <memory>
#include <new>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "notex_key_map.h"

extern "C" {
void *notex_reference_key_map_new() noexcept(false);
void notex_reference_key_map_delete(void *);
size_t notex_reference_key_map_sizeof();
void notex_reference_key_map_assign(void *, int, int, unsigned int) noexcept(false);
unsigned int notex_reference_key_map_find(const void *, int, int);
size_t notex_reference_key_map_count(const void *);
void notex_reference_key_map_entry(const void *, size_t, int *, int *, unsigned int *);
void notex_reference_key_map_clear(void *);
}
#ifdef NOTEX_KEY_MAP_ALLOCATION_TEST
static int failAllocation = -1;
void *operator new(size_t length) {
	if (failAllocation == 0) { failAllocation = -1; throw std::bad_alloc(); }
	if (failAllocation > 0) --failAllocation;
	if (void *value = std::malloc(length ? length : 1)) return value;
	throw std::bad_alloc();
}
void operator delete(void *value) noexcept { std::free(value); }
void operator delete(void *value, size_t) noexcept { std::free(value); }
#endif

extern "C" bool notex_compare_key_map_reference() {
	using namespace Scintilla;
	using namespace Scintilla::Internal;
	KeyMap port;
	std::unique_ptr<void, decltype(&notex_reference_key_map_delete)> original(notex_reference_key_map_new(), notex_reference_key_map_delete);
	if (sizeof(port) != notex_reference_key_map_sizeof() || port.GetKeyMap().size() != notex_reference_key_map_count(original.get())) return false;
	for (int key = -3; key < 512; ++key) for (int modifiers = -2; modifiers < 64; ++modifiers) {
		if (static_cast<unsigned int>(port.Find(static_cast<Keys>(key), static_cast<KeyMod>(modifiers))) != notex_reference_key_map_find(original.get(), key, modifiers)) return false;
	}
	uint32_t random = 0x79E8D0A4;
	for (int step = 0; step < 4096; ++step) {
		random = random * 1664525u + 1013904223u;
		const int key = static_cast<int>(random % 1031) - 7;
		const int modifiers = static_cast<int>((random >> 12) % 67) - 3;
		const unsigned int message = random ^ (random >> 15);
		port.AssignCmdKey(static_cast<Keys>(key), static_cast<KeyMod>(modifiers), static_cast<Message>(message));
		notex_reference_key_map_assign(original.get(), key, modifiers, message);
		if (static_cast<unsigned int>(port.Find(static_cast<Keys>(key), static_cast<KeyMod>(modifiers))) != notex_reference_key_map_find(original.get(), key, modifiers)) return false;
	}
	size_t index = 0;
	for (const auto &entry : port.GetKeyMap()) {
		int key = 0, modifiers = 0; unsigned int message = 0;
		notex_reference_key_map_entry(original.get(), index++, &key, &modifiers, &message);
		if (static_cast<int>(entry.first.key) != key || static_cast<int>(entry.first.modifiers) != modifiers || static_cast<unsigned int>(entry.second) != message) return false;
	}
	if (index != notex_reference_key_map_count(original.get())) return false;
	auto copy = port; auto moved = std::move(copy);
	if (moved.GetKeyMap().size() != port.GetKeyMap().size()) return false;
	port.Clear(); notex_reference_key_map_clear(original.get());
	if (!port.GetKeyMap().empty() || notex_reference_key_map_count(original.get()) != 0) return false;
#ifdef NOTEX_KEY_MAP_ALLOCATION_TEST
	for (int allocation = 0; allocation < 20; ++allocation) {
		bool firstThrown = false, secondThrown = false;
		failAllocation = allocation;
		try { auto value = std::make_unique<KeyMap>(); } catch (const std::bad_alloc &) { firstThrown = true; }
		failAllocation = allocation;
		try { notex_reference_key_map_delete(notex_reference_key_map_new()); } catch (const std::bad_alloc &) { secondThrown = true; }
		failAllocation = -1;
		if (firstThrown != secondThrown) return false;
	}
#endif
	std::puts("PASS original key-map defaults, ordering, 33990 lookups, assignments, map view, copies and exceptions");
	return true;
}
