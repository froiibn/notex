// Compare native selection updates with the original byte and virtual arithmetic.

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <new>
#include <cstdio>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#include "Selection.h"
#undef SELECTION_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/Selection.h"
#undef Scintilla

#ifdef NOTEX_SELECTION_ALLOCATION_TEST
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

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

template <typename Position>
Position Make(Sci::Position byte, Sci::Position space) {
	const std::string text = std::to_string(byte) + 'v' + std::to_string(space);
	std::string_view view(text);
	return Position(view);
}

template <typename A, typename B>
bool PositionSame(A a, B b) {
	return a.Position() == b.Position() && a.VirtualSpace() == b.VirtualSpace();
}

bool RangeSame(const Port::SelectionRange &a, const Original::SelectionRange &b) {
	return PositionSame(a.anchor, b.anchor) && PositionSame(a.caret, b.caret);
}

bool SelectionSame(const Port::Selection &a, const Original::Selection &b) {
	if (a.Count() != b.Count() || a.Main() != b.Main() || a.ToString() != b.ToString() ||
		!RangeSame(a.RectangularCopy(), b.RectangularCopy()) || a.Empty() != b.Empty() ||
		a.Length() != b.Length() || !PositionSame(a.Last(), b.Last()))
		return false;
	if (a.Count()) {
		if (!PositionSame(a.Limits().start, b.Limits().start) || !PositionSame(a.Limits().end, b.Limits().end))
			return false;
	}
	for (size_t index = 0; index < a.Count(); ++index) {
		if (!RangeSame(a.Range(index), b.Range(index)))
			return false;
	}
	for (Sci::Position position = -7; position < 90; ++position) {
		if (static_cast<int>(a.CharacterInSelection(position)) != static_cast<int>(b.CharacterInSelection(position)) ||
			static_cast<int>(a.InSelectionForEOL(position)) != static_cast<int>(b.InSelectionForEOL(position)) ||
			a.VirtualSpaceFor(position) != b.VirtualSpaceFor(position)) return false;
	}
	return true;
}

template<typename A, typename B>
bool CodecOne(const std::string &text) {
	std::string_view left(text), right(text);
	std::optional<A> first;
	std::optional<B> second;
	std::string errorA, errorB;
	try { first.emplace(left); } catch (const std::runtime_error &error) { errorA = error.what(); }
	try { second.emplace(right); } catch (const std::runtime_error &error) { errorB = error.what(); }
	return left == right && errorA == errorB && first.has_value() == second.has_value() &&
		(!first || first->ToString() == second->ToString());
}

bool Codecs() {
	for (const std::string text : {"", "0", "-0", "-1", "12v-4rest", "1v", "1v+2", "1v-", "1-2-3", "-3--7",
		" 1", "+1", "--1", "9223372036854775807", "-9223372036854775808", "9223372036854775808",
		"-9223372036854775809", "1v9223372036854775808", "2v-9223372036854775808", "한글"}) {
		if (!CodecOne<Port::SelectionPosition, Original::SelectionPosition>(text) ||
			!CodecOne<Port::SelectionRange, Original::SelectionRange>(text)) return false;
	}
	if (!CodecOne<Port::SelectionPosition, Original::SelectionPosition>(std::string(2048, '9'))) return false;
	for (const std::string text : {"", "0", "1-3", "2v-4--5v-9", "0,3v1-5v2", "R#2,0-5", "T#1,2v3-4", "L1-8",
		"#99,0,1", "#0", "#0,", "L", "#18446744073709551615,0", "0,garbage", "0,", "0,18446744073709551615",
		"R0v1--3v-4tail", "0v-2,x"}) {
		const Port::Selection first(text);
		const Original::Selection second(text);
		if (!SelectionSame(first, second)) { std::fprintf(stderr, "Selection codec mismatch: %s\n", text.c_str()); return false; }
	}
	return true;
}

bool AllocationFailures() {
#ifdef NOTEX_SELECTION_ALLOCATION_TEST
	for (int allocation = 0; allocation < 3; ++allocation) {
		Port::Selection first;
		Original::Selection second;
		for (int index = 1; index < 4; ++index) {
			first.AddSelectionWithoutTrim(Port::SelectionRange(index * 4));
			second.AddSelectionWithoutTrim(Original::SelectionRange(index * 4));
		}
		bool firstThrown = false, secondThrown = false;
		failAllocation = allocation;
		try { first.TentativeSelection(Port::SelectionRange(100)); } catch (const std::bad_alloc &) { firstThrown = true; }
		failAllocation = allocation;
		try { second.TentativeSelection(Original::SelectionRange(100)); } catch (const std::bad_alloc &) { secondThrown = true; }
		failAllocation = -1;
		if (firstThrown != secondThrown || !SelectionSame(first, second) || first.Tentative() != second.Tentative()) return false;
		first.TentativeSelection(Port::SelectionRange(104));
		second.TentativeSelection(Original::SelectionRange(104));
		if (!SelectionSame(first, second)) return false;
	}
#endif
	return true;
}

bool Compare() {
	if (!Codecs() || !AllocationFailures()) return false;
	uint32_t random = 0x9567f893;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 1024; ++sample) {
		const auto byte = [&]() { return static_cast<Sci::Position>(next() % 77) - 5; };
		const auto space = [&]() { return static_cast<Sci::Position>(next() % 21) - 4; };
		const auto caretByte = byte();
		const auto anchorByte = sample % 3 == 0 ? caretByte : byte();
		const auto caretSpace = space();
		const auto anchorSpace = space();
		const auto startByte = sample % 2 == 0 ? caretByte : byte();
		const auto changeLength = static_cast<Sci::Position>(next() % 15);
		const auto pointByte = sample % 5 == 0 ? anchorByte : byte();
		const auto pointSpace = space();
		const auto otherByte = sample % 7 == 0 ? caretByte : byte();
		const auto otherSpace = space();
		const auto portCaret = Make<Port::SelectionPosition>(caretByte, caretSpace);
		const auto originalCaret = Make<Original::SelectionPosition>(caretByte, caretSpace);
		const Port::SelectionRange port(portCaret, Make<Port::SelectionPosition>(anchorByte, anchorSpace));
		const Original::SelectionRange original(originalCaret, Make<Original::SelectionPosition>(anchorByte, anchorSpace));
		const auto portPoint = Make<Port::SelectionPosition>(pointByte, pointSpace);
		const auto originalPoint = Make<Original::SelectionPosition>(pointByte, pointSpace);
		const Port::SelectionRange portOther(portPoint, Make<Port::SelectionPosition>(otherByte, otherSpace));
		const Original::SelectionRange originalOther(originalPoint, Make<Original::SelectionPosition>(otherByte, otherSpace));
		for (bool insert : {false, true}) {
			for (bool equal : {false, true}) {
				auto a = portCaret;
				auto b = originalCaret;
				a.MoveForInsertDelete(insert, startByte, changeLength, equal);
				b.MoveForInsertDelete(insert, startByte, changeLength, equal);
				if (!PositionSame(a, b))
					return false;
			}
			auto a = port;
			auto b = original;
			a.MoveForInsertDelete(insert, startByte, changeLength);
			b.MoveForInsertDelete(insert, startByte, changeLength);
			if (!RangeSame(a, b))
				return false;
		}
		for (bool start : {false, true}) {
			auto a = port;
			auto b = original;
			if (start) {
				a.StartSet(portPoint);
				b.StartSet(originalPoint);
			} else {
				a.EndSet(portPoint);
				b.EndSet(originalPoint);
			}
			if (!RangeSame(a, b))
				return false;
		}
		const auto intersection = port.Intersect(portOther.AsSegment());
		const auto expected = original.Intersect(originalOther.AsSegment());
		if (!PositionSame(intersection.start, expected.start) || !PositionSame(intersection.end, expected.end))
			return false;
		auto a = port;
		auto b = original;
		if (a.Trim(portOther) != b.Trim(originalOther) || !RangeSame(a, b))
			return false;
		a = port;
		b = original;
		a.Truncate(startByte);
		b.Truncate(startByte);
		if (!RangeSame(a, b))
			return false;
		a = port;
		b = original;
		a.MinimizeVirtualSpace();
		b.MinimizeVirtualSpace();
		if (!RangeSame(a, b) || a.BackSpaceVirtual() != b.BackSpaceVirtual() || !RangeSame(a, b))
			return false;

		Port::Selection selection;
		Original::Selection before;
		selection.selType = Port::Selection::SelTypes::rectangle;
		before.selType = Original::Selection::SelTypes::rectangle;
		selection.Rectangular() = port;
		before.Rectangular() = original;
		selection.SetSelection(port);
		before.SetSelection(original);
		selection.AddSelectionWithoutTrim(portOther);
		before.AddSelectionWithoutTrim(originalOther);
		selection.MovePositions(sample % 2 != 0, startByte, changeLength);
		before.MovePositions(sample % 2 != 0, startByte, changeLength);
		selection.AddSelection(port);
		before.AddSelection(original);
		if (!SelectionSame(selection, before)) {
			std::fprintf(stderr, "Selection multiple/rectangle sample %d\n", sample);
			return false;
		}
		selection.AddSelectionWithoutTrim(port);
		before.AddSelectionWithoutTrim(original);
		selection.AddSelectionWithoutTrim(Port::SelectionRange(portCaret));
		before.AddSelectionWithoutTrim(Original::SelectionRange(originalCaret));
		selection.AddSelectionWithoutTrim(Port::SelectionRange(portCaret));
		before.AddSelectionWithoutTrim(Original::SelectionRange(originalCaret));
		selection.SetMain(sample % selection.Count());
		before.SetMain(sample % before.Count());
		if (!SelectionSame(selection, before)) return false;
		selection.TentativeSelection(port); before.TentativeSelection(original);
		if (!SelectionSame(selection, before) || selection.Tentative() != before.Tentative()) return false;
		selection.TentativeSelection(portOther); before.TentativeSelection(originalOther);
		if (!SelectionSame(selection, before)) return false;
		selection.CommitTentative(); before.CommitTentative();
		selection.RotateMain(); before.RotateMain();
		if (!SelectionSame(selection, before)) return false;
		selection.TrimOtherSelections(sample % selection.Count(), portOther);
		before.TrimOtherSelections(sample % before.Count(), originalOther);
		if (!SelectionSame(selection, before)) return false;
		selection.RemoveDuplicates(); before.RemoveDuplicates();
		if (!SelectionSame(selection, before)) return false;
		selection.Truncate(startByte); before.Truncate(startByte);
		if (!SelectionSame(selection, before)) return false;
		selection.DropSelection(sample % (selection.Count() + 2));
		before.DropSelection(sample % (before.Count() + 2));
		if (!SelectionSame(selection, before)) return false;
		selection.TrimSelection(portOther); before.TrimSelection(originalOther);
		if (!SelectionSame(selection, before)) return false;
	}
	return true;
}

}

extern "C" bool notex_compare_selection_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
