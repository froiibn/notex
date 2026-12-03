// Compare the Rust sparse-style policy with Scintilla's original implementation.

#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "Debugging.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef RUNSTYLES_H
#define Scintilla NotexRunAdapterControlOriginal
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/RunStyles.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexRunAdapterControlOriginal::Internal;

template <typename Store>
std::string Check(const Store &store) {
	try {
		store.Check();
		return {};
	} catch (const std::runtime_error &error) {
		return error.what();
	}
}

template <typename First, typename Second>
bool SameFill(First a, Second b) {
	return a.changed == b.changed && a.position == b.position && a.fillLength == b.fillLength;
}

template <typename Distance, typename Style>
bool SameAt(const Port::RunStyles<Distance, Style> &port, const Original::RunStyles<Distance, Style> &original,
	Distance position) {
	if (port.ValueAt(position) != original.ValueAt(position) ||
	    port.StartRun(position) != original.StartRun(position) ||
	    port.EndRun(position) != original.EndRun(position))
		return false;
	for (const Distance end : {position, port.Length(), static_cast<Distance>(port.Length() + 2)}) {
		if (port.FindNextChange(position, end) != original.FindNextChange(position, end))
			return false;
	}
	for (const auto style : {static_cast<Style>(0), static_cast<Style>(3), static_cast<Style>(-7)}) {
		if (port.Find(style, position) != original.Find(style, position))
			return false;
	}
	return true;
}

template <typename Distance, typename Style>
bool Same(const Port::RunStyles<Distance, Style> &port, const Original::RunStyles<Distance, Style> &original,
	const std::vector<Style> &dense) {
	if (port.Length() != original.Length() || port.Length() != static_cast<Distance>(dense.size()) ||
	    port.Runs() != original.Runs() || port.AllSame() != original.AllSame() ||
	    port.AllSameAs(0) != original.AllSameAs(0) || port.AllSameAs(3) != original.AllSameAs(3) ||
	    Check(port) != Check(original))
		return false;
	for (Distance position = 0; position <= port.Length() + 2; ++position) {
		if (!SameAt(port, original, position))
			return false;
		if (position < port.Length() && port.ValueAt(position) != dense[position])
			return false;
	}
	return true;
}

template <typename Distance, typename Style>
bool CheckHistory() {
	Port::RunStyles<Distance, Style> port;
	Original::RunStyles<Distance, Style> original;
	std::vector<Style> dense;
	uint32_t random = 0x32adf749;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 9;
	};
	for (int step = 0; step < 3200; ++step) {
		const auto style = static_cast<Style>(static_cast<int>(next() % 13) - 7);
		const auto position = static_cast<Distance>(next() % (dense.size() + 1));
		const auto remaining = static_cast<Distance>(dense.size() - position);
		const auto kind = next() % 10;
		if (kind < 3 || dense.empty()) {
			const auto length = static_cast<Distance>(1 + next() % 8);
			const Style at = position < static_cast<Distance>(dense.size()) ? dense[position] : 1;
			const Style inserted = position > 0 && at != 0 ? dense[position - 1] : 0;
			port.InsertSpace(position, length);
			original.InsertSpace(position, length);
			dense.insert(dense.begin() + position, length, inserted);
		} else if (kind < 6) {
			// Include negative length and over-end requests in the no-op contract.
			const auto length = static_cast<Distance>(next() % (remaining + 3)) - 1;
			const auto before = original.FillRange(position, style, length);
			const auto after = port.FillRange(position, style, length);
			if (!SameFill(before, after))
				return false;
			if (length > 0 && length <= remaining)
				std::fill_n(dense.begin() + position, length, style);
		} else if (kind < 9) {
			const auto length = static_cast<Distance>(next() % (remaining + 1));
			port.DeleteRange(position, length);
			original.DeleteRange(position, length);
			dense.erase(dense.begin() + position, dense.begin() + position + length);
		} else if (step % 3 == 0) {
			port.DeleteAll();
			original.DeleteAll();
			dense.clear();
		} else {
			port.SetValueAt(position, style);
			original.SetValueAt(position, style);
			if (remaining > 0)
				dense[position] = style;
		}
		if (!Same(port, original, dense)) {
			std::fprintf(stderr, "RunStyles %zu-bit position and %zu-bit style, step %d (kind %u)\n",
				sizeof(Distance) * CHAR_BIT, sizeof(Style) * CHAR_BIT, step, kind);
			return false;
		}
		if (step % 83 == 0) {
			auto copy = port;
			auto refCopy = original;
			port = std::move(copy);
			original = std::move(refCopy);
			if (!Same(port, original, dense))
				return false;
		}
	}
	return true;
}

template <typename Distance>
bool CheckSparse() {
	Port::RunStyles<Distance, int> port;
	Original::RunStyles<Distance, int> original;
	const auto length = static_cast<Distance>(sizeof(Distance) > sizeof(int) ? INT64_C(0x200000010) : INT64_C(0x50000010));
	port.InsertSpace(0, length);
	original.InsertSpace(0, length);
	const std::array<Distance, 4> positions{0, 5, length / 2, length - 2};
	for (const Distance pos : positions) {
		if (!SameFill(port.FillRange(pos, 3, 2), original.FillRange(pos, 3, 2)))
			return false;
	}
	for (const Distance pos : positions) {
		for (const auto delta : {-1, 0, 1, 2}) {
			if (!SameAt(port, original, static_cast<Distance>(pos + delta)))
				return false;
		}
	}
	port.DeleteRange(4, length / 2);
	original.DeleteRange(4, length / 2);
	return port.Length() == original.Length() && port.Runs() == original.Runs() &&
	       Check(port) == Check(original) && SameAt(port, original, port.Length() - 1);
}

}

extern "C" bool notex_compare_run_adapter_control_reference() noexcept {
	try {
		if (!CheckHistory<int, int>() || !CheckHistory<int, char>() || !CheckSparse<int>())
			return false;
#if (PTRDIFF_MAX != INT_MAX) || defined(PTRDIFF_DOESNT_ALIAS_INT)
		if (!CheckHistory<ptrdiff_t, int>() || !CheckHistory<ptrdiff_t, char>() || !CheckSparse<ptrdiff_t>())
			return false;
#endif
		std::printf("RunStyles adapter original differential passed: 12800 mutations and int32/int64 sparse histories\n");
		return true;
	} catch (const std::exception &error) {
		std::fprintf(stderr, "RunStyles exception: %s\n", error.what());
		return false;
	} catch (...) {
		return false;
	}
}
#define Scintilla NotexRunAdapterControlOriginal
#include "../../scintilla/src/RunStyles.cxx"
#undef Scintilla
