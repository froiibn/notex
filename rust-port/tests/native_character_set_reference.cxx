// Compare the generated native ABI adapter with the untouched original template.
#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "CharacterSet.h"
#undef CHARACTERSET_H
#define Lexilla NotexReferenceCharacterSet
#include "../../lexilla/lexlib/CharacterSet.h"
#undef Lexilla

namespace {
template<int N>
bool Equal(const Lexilla::CharacterSetArray<N> &port, const NotexReferenceCharacterSet::CharacterSetArray<N> &original)
{
	static_assert(sizeof(port) == sizeof(original));
	static_assert(alignof(decltype(port)) == alignof(decltype(original)));
	static_assert(sizeof(port) == ((N-1)/8) + 2);
	static_assert(std::is_standard_layout_v<Lexilla::CharacterSetArray<N>>);
	static_assert(std::is_trivially_copyable_v<Lexilla::CharacterSetArray<N>>);
	if (std::memcmp(&port, &original, sizeof(port))) return false;
	for (int value = 0; value < N + 5; ++value) {
		if (port.Contains(value) != original.Contains(value)) return false;
	}
	for (int value = 0; value < 256; ++value) {
		if (port.Contains(static_cast<char>(value)) != original.Contains(static_cast<char>(value))) return false;
	}
	for (const int value : {256, 1024, 0xFFFF, 0x10FFFF, INT_MAX}) {
		if (port.Contains(value) != original.Contains(value)) return false;
	}
#ifdef NDEBUG
	for (const int value : {-1, -128, INT_MIN}) {
		if (port.Contains(value) != original.Contains(value)) return false;
	}
#endif
	return true;
}

template<int N>
bool Matrix()
{
	using Port = Lexilla::CharacterSetArray<N>;
	using Original = NotexReferenceCharacterSet::CharacterSetArray<N>;
	std::string initial;
	for (const unsigned char value : std::string("._9aAzZ\x01\x07\x7F\x80\xFF")) {
		if (value < N) initial.push_back(static_cast<char>(value));
	}
	std::string allBytes;
	for (int value = 1; value < std::min(N, 256); ++value) allBytes.push_back(static_cast<char>(value));
	for (int base = 0; base < (N >= 123 ? 8 : 1); ++base) {
		for (const bool after : {false, true}) {
			Port port(static_cast<typename Port::setBase>(base), initial.c_str(), after);
			Original original(static_cast<typename Original::setBase>(base), initial.c_str(), after);
			if (!Equal(port, original)) return false;
			Port legacy(static_cast<typename Port::setBase>(base), initial.c_str(), N, after);
			Original oldLegacy(static_cast<typename Original::setBase>(base), initial.c_str(), N, after);
			if (!Equal(legacy, oldLegacy) || !Equal(legacy, original)) return false;
			Port textOnly(initial.c_str(), after);
			Original oldTextOnly(initial.c_str(), after);
			if (!Equal(textOnly, oldTextOnly)) return false;
			if constexpr (N > 0) {
				for (int step = 0; step < N; ++step) {
					const int value = (step * 73 + 19) % N;
					port.Add(value); original.Add(value);
					port.Add(value); original.Add(value);
					if (!port.Contains(value) || (step % 31 == 0 && !Equal(port, original))) return false;
				}
			}
			if (!Equal(port, original)) return false;
			port.AddString(allBytes.c_str()); original.AddString(allBytes.c_str());
			port.AddString(""); original.AddString("");
			if (!Equal(port, original)) return false;
			// Ordinary copies, moves and vector relocation must keep inline storage independent.
			auto copy = legacy; auto oldCopy = oldLegacy;
			if constexpr (N > 0) { copy.Add(0); oldCopy.Add(0); }
			if (!Equal(copy, oldCopy) || !Equal(legacy, oldLegacy)) return false;
			textOnly = copy; oldTextOnly = oldCopy;
			std::swap(textOnly, legacy); std::swap(oldTextOnly, oldLegacy);
			std::vector<Port> copies; std::vector<Original> oldCopies;
			for (int count = 0; count < 65; ++count) { copies.push_back(copy); oldCopies.push_back(oldCopy); }
			if (!Equal(textOnly, oldTextOnly) || !Equal(legacy, oldLegacy) || !Equal(copies.back(), oldCopies.back())) return false;
		}
	}
	Port empty; Original oldEmpty;
	if (!Equal(empty, oldEmpty)) return false;
	if constexpr (N > 122) {
		const char nul[] = {'a', 0, 'z', 0};
		empty.AddString(nul); oldEmpty.AddString(nul);
		if (!Equal(empty, oldEmpty) || empty.Contains('z')) return false;
	}
	if constexpr (N >= 256) {
		empty.AddString("한글"); oldEmpty.AddString("한글");
		if (!Equal(empty, oldEmpty)) return false;
	}
	return true;
}

bool AliasedInput()
{
	Lexilla::CharacterSet port;
	NotexReferenceCharacterSet::CharacterSet original;
	port.Add(3); original.Add(3);
	// Adding byte 8 modifies the next input byte; it then adds byte 1.
	port.AddString(reinterpret_cast<const char *>(&port));
	original.AddString(reinterpret_cast<const char *>(&original));
	return Equal(port, original) && port.Contains(1) && port.Contains(8);
}

bool SafeInvalidAdds()
{
#ifdef NDEBUG
	struct Guarded {
		unsigned char before[8];
		Lexilla::CharacterSet set;
		unsigned char after[8];
	} guarded{{1,2,3,4,5,6,7,8}, Lexilla::CharacterSet("A", true), {8,7,6,5,4,3,2,1}};
	const auto snapshot = guarded;
	// The original release Add is undefined for these inputs. Test only the safe adapter.
	for (const int value : {-1, INT_MIN, 128, 256, INT_MAX}) guarded.set.Add(value);
	if (std::memcmp(&guarded, &snapshot, sizeof(guarded))) return false;
	guarded.set.AddString("\xFFz");
	if (!guarded.set.Contains('A') || !guarded.set.Contains('z') || !guarded.set.Contains(128) ||
		std::memcmp(guarded.before, snapshot.before, 8) || std::memcmp(guarded.after, snapshot.after, 8)) return false;
#endif
	return true;
}
}

extern "C" bool notex_compare_character_set_reference()
{
	if (!Matrix<0>() || !Matrix<1>() || !Matrix<7>() || !Matrix<8>() || !Matrix<9>() || !Matrix<63>() || !Matrix<64>() ||
		!Matrix<127>() || !Matrix<128>() || !Matrix<129>() || !Matrix<255>() || !Matrix<256>() || !Matrix<257>() ||
		!Matrix<512>() || !Matrix<1025>() || !AliasedInput() || !SafeInvalidAdds()) {
		std::fputs("CharacterSetArray original comparison failed\n", stderr);
		return false;
	}
	std::puts("PASS original CharacterSetArray: 15 sizes, base sets, byte layout, signed chars, copies, aliases and bounds");
	return true;
}
