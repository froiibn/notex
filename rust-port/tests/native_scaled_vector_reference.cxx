// Verify adaptive undo positions across all native byte widths and retained values.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"

namespace Scintilla::Internal {
enum class ActionType : unsigned char;
struct Action;
}
#include "UndoHistory.h"
#undef UNDOHISTORY_H
#define Scintilla NotexReferenceScintilla
namespace Scintilla::Internal {
enum class ActionType : unsigned char;
struct Action;
}
#include "../../scintilla/src/UndoHistory.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

bool Same(const Port::ScaledVector &port, const Original::ScaledVector &original) {
	if (port.Size() != original.Size() || port.SizeInBytes() != original.SizeInBytes())
		return false;
	for (size_t index = 0; index < port.Size(); ++index) {
		if (port.ValueAt(index) != original.ValueAt(index) || port.SignedValueAt(index) != original.SignedValueAt(index))
			return false;
	}
	return true;
}

bool Compare() {
	Port::ScaledVector packed;
	Original::ScaledVector reference;
	packed.ReSize(19);
	reference.ReSize(19);
	for (size_t width = 1; width <= sizeof(size_t); ++width) {
		const size_t limit = SIZE_MAX >> ((sizeof(size_t) - width) * 8);
		for (size_t index = 0; index < packed.Size(); ++index) {
			const size_t value = limit - index * 7;
			packed.SetValueAt(index, value);
			reference.SetValueAt(index, value);
			if (!Same(packed, reference) || packed.SizeInBytes() != width * packed.Size())
				return false;
		}
	}
	packed.Clear();
	reference.Clear();
	packed.PushBack();
	reference.PushBack();
	if (!Same(packed, reference) || packed.SizeInBytes() != sizeof(size_t))
		return false;

	uint64_t random = UINT64_C(0x1b3c9a59b1412a5d);
	const auto next = [&]() {
		random ^= random << 13;
		random ^= random >> 7;
		random ^= random << 17;
		return static_cast<size_t>(random);
	};
	for (int sample = 0; sample < 128; ++sample) {
		Port::ScaledVector current;
		Original::ScaledVector before;
		const auto maxWidth = 1 + static_cast<size_t>(sample) % sizeof(size_t);
		const size_t mask = SIZE_MAX >> ((sizeof(size_t) - maxWidth) * 8);
		for (int step = 0; step < 256; ++step) {
			const auto size = before.Size();
			const auto option = size == 0 ? 0 : next() % 12;
			switch (option) {
			case 0: {
				const auto length = next() % 100;
				current.ReSize(length);
				before.ReSize(length);
				break;
			}
			case 1: {
				const auto length = next() % size;
				current.Truncate(length);
				before.Truncate(length);
				break;
			}
			case 2:
				current.Clear();
				before.Clear();
				break;
			case 3:
				current.PushBack();
				before.PushBack();
				break;
			case 4: {
				const auto index = next() % size;
				current.ClearValueAt(index);
				before.ClearValueAt(index);
				break;
			}
			default: {
				const auto index = next() % size;
				const auto value = next() & mask;
				current.SetValueAt(index, value);
				before.SetValueAt(index, value);
				break;
			}
			}
			if (!Same(current, before)) {
				std::fprintf(stderr, "ScaledVector sample %d, step %d\n", sample, step);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_scaled_vector_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
