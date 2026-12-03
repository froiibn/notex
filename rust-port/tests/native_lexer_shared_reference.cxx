#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <limits>
#include <map>
#include <new>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "CharacterSet.h"
#include "SparseState.h"
#include "SubStyles.h"
#undef CHARACTERSET_H
#undef SPARSESTATE_H
#undef SUBSTYLES_H
#define Lexilla NotexSharedOriginal
#include "../../lexilla/lexlib/CharacterSet.h"
#include "../../lexilla/lexlib/SparseState.h"
#include "../../lexilla/lexlib/SubStyles.h"
#undef Lexilla

extern "C" size_t notex_subword_live_count();
#ifdef NOTEX_SHARED_ALLOCATION_TEST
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

namespace {
namespace Original = NotexSharedOriginal;

template <typename T> T Value(unsigned value) {
	if constexpr (std::is_same_v<T, int>) return static_cast<int>(value % 9) - 4;
	else if constexpr (std::is_same_v<T, std::string>) return std::string(value % 5, static_cast<char>(value % 256));
	else return {static_cast<int>(value % 3), static_cast<int>(value % 7)};
}
template <typename T>
bool SparseEqual(Lexilla::SparseState<T> &port, Original::SparseState<T> &original) {
	static_assert(sizeof(port) == sizeof(original));
	static_assert(alignof(decltype(port)) == alignof(decltype(original)));
	if (port.size() != original.size()) return false;
	for (int position = -15; position <= 140; position += 3) if (port.ValueAt(position) != original.ValueAt(position)) return false;
	return true;
}
template <typename T>
bool Sparse() {
	Lexilla::SparseState<T> port; Original::SparseState<T> original;
	unsigned seed = 0xF1A28179;
	for (int iteration = 0; iteration < 2400; ++iteration) {
		seed = seed * 1664525U + 1013904223U;
		const int position = static_cast<int>(seed % 120) - 10;
		switch ((seed >> 16) % 5) {
		case 0: case 1: port.Set(position, Value<T>(seed >> 5)); original.Set(position, Value<T>(seed >> 5)); break;
		case 2: if (port.Delete(position) != original.Delete(position)) return false; break;
		case 3: if (port.StartAt(position) != original.StartAt(position)) return false; break;
		case 4: {
			Lexilla::SparseState<T> other(position); Original::SparseState<T> oldOther(position);
			for (int index = 0; index < 6; ++index) { other.Set(position + index * 4, Value<T>(seed + index)); oldOther.Set(position + index * 4, Value<T>(seed + index)); }
			const int ignore = static_cast<int>((seed >> 8) % 100);
			if (port.Merge(other, ignore) != original.Merge(oldOther, ignore)) return false;
			break;
		}
		}
		if (!SparseEqual(port, original)) return false;
		if (iteration % 17 == 0) {
			auto copy = port; auto oldCopy = original;
			copy.Set(50, Value<T>(seed)); oldCopy.Set(50, Value<T>(seed));
			if (!SparseEqual(copy, oldCopy) || !SparseEqual(port, original)) return false;
			copy = port; oldCopy = original;
			if (!SparseEqual(copy, oldCopy)) return false;
		}
	}
	return true;
}

struct Throwing {
	static bool defaultThrows, equalityThrows;
	int value = 0;
	Throwing() { if (defaultThrows) throw std::runtime_error("default"); }
	explicit Throwing(int value_) : value(value_) {}
	bool operator!=(const Throwing &other) const { return value != other.value; }
	bool operator==(const Throwing &other) const { if (equalityThrows) throw std::runtime_error("equality"); return value == other.value; }
};
bool Throwing::defaultThrows = false;
bool Throwing::equalityThrows = false;
bool SparseExceptions() {
	Lexilla::SparseState<Throwing> port; Original::SparseState<Throwing> original;
	port.Set(0, Throwing(1)); original.Set(0, Throwing(1));
	port.Set(10, Throwing(2)); original.Set(10, Throwing(2));
	bool first = false, second = false;
	Throwing::defaultThrows = true;
	try { port.Set(5, Throwing(3)); } catch (const std::runtime_error &) { first = true; }
	try { original.Set(5, Throwing(3)); } catch (const std::runtime_error &) { second = true; }
	Throwing::defaultThrows = false;
	if (!first || !second || !SparseEqual(port, original)) return false;
	Lexilla::SparseState<Throwing> other(5); Original::SparseState<Throwing> oldOther(5);
	other.Set(5, Throwing(3)); oldOther.Set(5, Throwing(3));
	first = second = false;
	Throwing::equalityThrows = true;
	try { port.Merge(other, 100); } catch (const std::runtime_error &) { first = true; }
	try { original.Merge(oldOther, 100); } catch (const std::runtime_error &) { second = true; }
	Throwing::equalityThrows = false;
	return first && second && SparseEqual(port, original) && port.size() == 1;
}

const std::array<std::string, 16> samples = {"", "alpha", "ALPHA", "Beta", "beta", "mixed", "MiXeD", "duplicate", "한글", "é", "a\vb", "a\fb", std::string("a\0b", 3), "x", "z", std::string(2048, 'q')};
bool WordEqual(const Lexilla::WordClassifier &port, const Original::WordClassifier &original) {
	static_assert(sizeof(port) == sizeof(original));
	static_assert(alignof(decltype(port)) == alignof(decltype(original)));
	static_assert(std::is_nothrow_move_constructible_v<Lexilla::WordClassifier> == std::is_nothrow_move_constructible_v<Original::WordClassifier>);
	if (port.Base() != original.Base() || port.Start() != original.Start() || port.Last() != original.Last() || port.Length() != original.Length()) return false;
	for (int style = -20; style < 400; ++style) if (port.IncludesStyle(style) != original.IncludesStyle(style)) return false;
	for (const auto &word : samples) if (port.ValueFor(word) != original.ValueFor(word)) return false;
	return true;
}
bool Words() {
	Lexilla::WordClassifier port(7); Original::WordClassifier original(7);
	if (!WordEqual(port, original)) return false;
	for (const int first : {-10, 0, 128, 250, 270}) for (const int length : {-3, 0, 1, 8, 64}) {
		port.Allocate(first, length); original.Allocate(first, length);
		for (const bool lower : {false, true}) {
			for (const int style : {first, first + 1, -1, 300}) {
				for (const auto input : std::array<const char *, 6>{nullptr, "", "alpha ALPHA Beta mixed MiXeD duplicate", " \t\r\nalpha\tBeta\rduplicate\n", "한글 é a\vb a\fb", "duplicate x duplicate"}) {
					port.SetIdentifiers(style, input, lower); original.SetIdentifiers(style, input, lower);
					if (!WordEqual(port, original)) return false;
				}
			}
		}
		auto copy = port; auto oldCopy = original;
		copy.SetIdentifiers(9, "alpha x", false); oldCopy.SetIdentifiers(9, "alpha x", false);
		if (!WordEqual(copy, oldCopy) || !WordEqual(port, original)) return false;
		copy = copy; oldCopy = oldCopy;
		auto moved = std::move(copy); auto oldMoved = std::move(oldCopy);
		if (!WordEqual(moved, oldMoved)) return false;
		copy.Allocate(12, 4); oldCopy.Allocate(12, 4);
		copy = std::move(moved); oldCopy = std::move(oldMoved);
		if (!WordEqual(copy, oldCopy)) return false;
		std::swap(copy, port); std::swap(oldCopy, original);
		copy.RemoveStyle(9); oldCopy.RemoveStyle(9);
		if (!WordEqual(copy, oldCopy) || !WordEqual(port, original)) return false;
	}
	port.Clear(); original.Clear();
	return WordEqual(port, original);
}
bool StylesEqual(Lexilla::SubStyles &port, Original::SubStyles &original, const std::string &bases) {
	static_assert(sizeof(port) == sizeof(original));
	static_assert(alignof(decltype(port)) == alignof(decltype(original)));
	if (port.DistanceToSecondaryStyles() != original.DistanceToSecondaryStyles() || port.FirstAllocated() != original.FirstAllocated() || port.LastAllocated() != original.LastAllocated()) return false;
	for (int style = -20; style < 400; ++style) if (port.BaseStyle(style) != original.BaseStyle(style) || port.Start(style) != original.Start(style) || port.Length(style) != original.Length(style)) return false;
	if (!bases.empty()) for (const int base : {1, 7, 12, 99, -1, -128}) if (!WordEqual(port.Classifier(base), original.Classifier(base))) return false;
	return true;
}
bool Styles() {
	for (const auto &bases : {std::string(), std::string("\1\7\14"), std::string("\7\7\1"), std::string("\x80\xFF\1")}) {
		for (const int first : {-3, 128, 250, 270}) {
			Lexilla::SubStyles port(bases.c_str(), first, 64, 0x40); Original::SubStyles original(bases.c_str(), first, 64, 0x40);
			if (!StylesEqual(port, original, bases)) return false;
			for (const int base : {1, 7, 12, 99, -1, -128}) for (const int amount : {0, 1, 4, 17, 64, 100}) {
				const int allocated = port.Allocate(base, amount);
				if (allocated != original.Allocate(base, amount)) return false;
				for (const int style : {allocated, allocated + 1, -1, 300}) {
					port.SetIdentifiers(style, "alpha ALPHA Beta 한글 duplicate", false); original.SetIdentifiers(style, "alpha ALPHA Beta 한글 duplicate", false);
					port.SetIdentifiers(style, "alpha MiXeD é", true); original.SetIdentifiers(style, "alpha MiXeD é", true);
				}
				if (!StylesEqual(port, original, bases)) return false;
			}
			auto copy = port; auto oldCopy = original;
			copy.Free(); oldCopy.Free();
			if (!StylesEqual(copy, oldCopy, bases) || !StylesEqual(port, original, bases)) return false;
			copy = port; oldCopy = original;
			if (!StylesEqual(copy, oldCopy, bases)) return false;
			port.Free(); original.Free();
			if (!StylesEqual(port, original, bases)) return false;
		}
	}
	return true;
}

enum class Wide : unsigned long long { maximum = ~0ULL, small = 7 };
struct Generic {
	int value;
	static int comparisons;
	bool operator==(const Generic &other) const noexcept { ++comparisons; return value == other.value; }
};
int Generic::comparisons = 0;
static_assert(Lexilla::IsADigit('9') && !Lexilla::IsADigit('x'));
static_assert(Lexilla::IsADigit('F', 16) && !Lexilla::IsADigit('G', 16));
static_assert(Lexilla::IsASpace('\n') && Lexilla::isoperator('~') && Lexilla::iswordchar('_'));
static_assert(Lexilla::AnyOf(-1, 2U, ~0U) && !Lexilla::AnyOf(4));
static_assert(Lexilla::AnyOf(Wide::small, Wide::maximum, Wide::small));
static_assert(Lexilla::MakeLowerCase('A') == 'a' && Lexilla::MakeUpperCase('z') == 'Z');
static_assert(Lexilla::StartsWith("abc", 'a') && !Lexilla::StartsWith({}, 'a'));
bool Characters() {
	using Predicate = bool (*)(int) noexcept;
	const Predicate port[] = {Lexilla::IsASpace, Lexilla::IsASpaceOrTab, Lexilla::IsADigit, Lexilla::IsAHeXDigit, Lexilla::IsAnOctalDigit, Lexilla::IsASCII,
		Lexilla::IsLowerCase, Lexilla::IsUpperCase, Lexilla::IsUpperOrLowerCase, Lexilla::IsAlphaNumeric, Lexilla::isspacechar, Lexilla::iswordchar, Lexilla::iswordstart, Lexilla::isoperator, Lexilla::IsAGraphic};
	const Predicate original[] = {Original::IsASpace, Original::IsASpaceOrTab, Original::IsADigit, Original::IsAHeXDigit, Original::IsAnOctalDigit, Original::IsASCII,
		Original::IsLowerCase, Original::IsUpperCase, Original::IsUpperOrLowerCase, Original::IsAlphaNumeric, Original::isspacechar, Original::iswordchar, Original::iswordstart, Original::isoperator, Original::IsAGraphic};
	for (int ch = -1024; ch <= 2048; ++ch) {
		volatile int input = ch;
		for (size_t index = 0; index < std::size(port); ++index) if (port[index](input) != original[index](input)) return false;
		for (int base = -20; base < 300; ++base) if (Lexilla::IsADigit(input, base) != Original::IsADigit(input, base)) return false;
		if (Lexilla::MakeUpperCase(input) != Original::MakeUpperCase(input) || Lexilla::MakeLowerCase(input) != Original::MakeLowerCase(input) ||
			Lexilla::MakeUpperCase(static_cast<char>(input)) != Original::MakeUpperCase(static_cast<char>(input)) ||
			Lexilla::MakeLowerCase(static_cast<unsigned char>(input)) != Original::MakeLowerCase(static_cast<unsigned char>(input))) return false;
		if (Lexilla::AnyOf(input, 2U, -1, 7LL, 0xFFFFFFFFFFFFFFFFULL) != Original::AnyOf(input, 2U, -1, 7LL, 0xFFFFFFFFFFFFFFFFULL)) return false;
	}
	for (const long long input : {LLONG_MIN, -1LL, 65LL, 97LL, LLONG_MAX}) if (Lexilla::MakeLowerCase(input) != Original::MakeLowerCase(input) || Lexilla::MakeUpperCase(input) != Original::MakeUpperCase(input)) return false;
	volatile unsigned long long maximum = ~0ULL;
	if (Lexilla::AnyOf(maximum, -1, 1U) != Original::AnyOf(maximum, -1, 1U) ||
		Lexilla::AnyOf(static_cast<Wide>(maximum), Wide::maximum, Wide::small) != Original::AnyOf(static_cast<Wide>(maximum), Wide::maximum, Wide::small)) return false;
	for (const auto &sample : {std::string(), std::string("alpha"), std::string("\0after", 6), std::string("한글")}) for (int first = -128; first <= 127; ++first) {
		if (Lexilla::StartsWith(sample, static_cast<char>(first)) != Original::StartsWith(sample, static_cast<char>(first))) return false;
	}
	Generic::comparisons = 0;
	if (!Lexilla::AnyOf(Generic{7}, Generic{1}, Generic{7}, Generic{9}) || Generic::comparisons != 2) return false;
	volatile double floating = 97.5;
	return Lexilla::MakeUpperCase(floating) == Original::MakeUpperCase(floating);
}

bool AllocationExceptions() {
#ifdef NOTEX_SHARED_ALLOCATION_TEST
	for (int fail = 0; fail < 24; ++fail) {
		const size_t before = notex_subword_live_count();
		bool first = false, second = false;
		failAllocation = fail;
		try { Lexilla::SubStyles value("\1\2\3\4\5"); } catch (const std::bad_alloc &) { first = true; }
		failAllocation = fail;
		try { Original::SubStyles value("\1\2\3\4\5"); } catch (const std::bad_alloc &) { second = true; }
		failAllocation = -1;
		if (first != second || before != notex_subword_live_count()) return false;
	}
#endif
	return true;
}
}

extern "C" bool notex_compare_lexer_shared_reference() {
	const size_t before = notex_subword_live_count();
	if (!Sparse<int>() || !Sparse<std::string>() || !Sparse<std::vector<int>>() || !SparseExceptions()) { std::fputs("SparseState comparison failed\n", stderr); return false; }
	if (!Words() || !Styles() || !AllocationExceptions() || before != notex_subword_live_count()) { std::fputs("SubStyles comparison/cleanup failed\n", stderr); return false; }
	if (!Characters()) { std::fputs("character helper comparison failed\n", stderr); return false; }
	std::puts("PASS original SparseState, SubStyles, WordClassifier and runtime/constexpr character helpers");
	return true;
}
