// Compare native indicator list edits with the original Scintilla implementation.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "Decoration.h"
#undef SPLITVECTOR_H
#undef PARTITIONING_H
#undef RUNSTYLES_H
#undef DECORATION_H
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "RunStyles.h"
#include "Decoration.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;
using Sci::Position;

template <typename PortFill, typename OriginalFill>
bool SameFill(PortFill port, OriginalFill original) {
	return port.changed == original.changed && port.position == original.position &&
		port.fillLength == original.fillLength;
}

bool SameAt(Port::IDecorationList &port, Original::IDecorationList &original, Position pos, int indicator) {
	return port.AllOnFor(pos) == original.AllOnFor(pos) &&
	       port.ValueAt(indicator, pos) == original.ValueAt(indicator, pos) &&
	       port.Start(indicator, pos) == original.Start(indicator, pos) &&
	       port.End(indicator, pos) == original.End(indicator, pos);
}

bool Same(Port::IDecorationList &port, Original::IDecorationList &original, Position length) {
	if (port.GetCurrentIndicator() != original.GetCurrentIndicator() ||
	    port.GetCurrentValue() != original.GetCurrentValue() ||
	    port.ClickNotified() != original.ClickNotified() || port.View().size() != original.View().size())
		return false;
	for (size_t index = 0; index < port.View().size(); ++index) {
		const auto *a = port.View()[index];
		const auto *b = original.View()[index];
		if (a->Indicator() != b->Indicator() || a->Length() != b->Length() ||
		    a->Empty() != b->Empty() || a->Runs() != b->Runs() || a->Length() != length)
			return false;
	}
	for (Position pos = 0; pos <= length + 1; ++pos) {
		if (!SameAt(port, original, pos, port.GetCurrentIndicator()) ||
		    !SameAt(port, original, pos, 36))
			return false;
		for (const auto *deco : port.View()) {
			if (!SameAt(port, original, pos, deco->Indicator()))
				return false;
		}
	}
	return true;
}

bool History(bool large) {
	auto port = Port::DecorationListCreate(large);
	auto original = Original::DecorationListCreate(large);
	uint32_t random = 0x21be4ebd;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	Position length = 0;
	for (int step = 0; step < 4200; ++step) {
		const auto kind = next() % 13;
		const Position pos = next() % (length + 1);
		if (kind < 3 && length < 150) {
			const Position insertion = kind == 2 ? length : pos;
			const Position count = next() % 8 + 1;
			port->InsertSpace(insertion, count);
			original->InsertSpace(insertion, count);
			length += count;
		} else if (kind < 5 && length > 0) {
			const Position count = next() % (length - pos + 1);
			port->DeleteRange(pos, count);
			original->DeleteRange(pos, count);
			length -= count;
		} else if (kind < 9) {
			const int indicator = next() % 35;
			const int value = static_cast<int>(next() % 7) - 3;
			if (kind < 8) {
				port->SetCurrentIndicator(indicator);
				original->SetCurrentIndicator(indicator);
			}
			if (kind == 7) {
				port->SetCurrentValue(value);
				original->SetCurrentValue(value);
			}
			const Position count = next() % (length - pos + 3);
			if (!SameFill(port->FillRange(pos, value, count), original->FillRange(pos, value, count)))
				return false;
		} else if (kind < 11) {
			port->DeleteLexerDecorations();
			original->DeleteLexerDecorations();
		} else {
			const bool clicked = next() % 2 == 0;
			port->SetClickNotified(clicked);
			original->SetClickNotified(clicked);
		}
		if (!Same(*port, *original, length)) {
			std::fprintf(stderr, "DecorationList large=%d, step %d (kind %u)\n", large, step, kind);
			return false;
		}
	}
	return true;
}

bool Specific() {
	auto port = Port::DecorationListCreate(false);
	auto original = Original::DecorationListCreate(false);
	port->InsertSpace(0, 12);
	original->InsertSpace(0, 12);
	port->SetCurrentIndicator(30);
	original->SetCurrentIndicator(30);
	port->FillRange(2, 7, 10);
	original->FillRange(2, 7, 10);
	const auto *saved = port->View().front();
	port->SetCurrentIndicator(3);
	original->SetCurrentIndicator(3);
	port->FillRange(0, 1, 12);
	original->FillRange(0, 1, 12);
	if (port->View().back() != saved)
		return false;
	port->DeleteLexerDecorations();
	original->DeleteLexerDecorations();
	port->InsertSpace(12, 3);
	original->InsertSpace(12, 3);
	if (!Same(*port, *original, 15) || port->ValueAt(30, 12) != 0 || port->View().front() != saved)
		return false;
	auto single = Port::DecorationCreate(true, 17);
	auto refSingle = Original::DecorationCreate(true, 17);
	single->InsertSpace(0, 8);
	refSingle->InsertSpace(0, 8);
	single->SetValueAt(3, 4);
	refSingle->SetValueAt(3, 4);
	if (single->Length() != refSingle->Length() || single->Runs() != refSingle->Runs() ||
	    single->ValueAt(3) != refSingle->ValueAt(3) || single->Indicator() != refSingle->Indicator())
		return false;
	if constexpr (sizeof(Position) > 4) {
		const auto large = static_cast<Position>(INT64_C(0x200000010));
		auto portLarge = Port::DecorationListCreate(true);
		auto originalLarge = Original::DecorationListCreate(true);
		portLarge->InsertSpace(0, large);
		originalLarge->InsertSpace(0, large);
		portLarge->SetCurrentIndicator(31);
		originalLarge->SetCurrentIndicator(31);
		if (!SameFill(portLarge->FillRange(large - 5, 9, 4), originalLarge->FillRange(large - 5, 9, 4)) ||
		    !SameAt(*portLarge, *originalLarge, large - 4, 31))
			return false;
	}
	return true;
}

}

extern "C" bool notex_compare_decoration_reference() noexcept {
	try {
		return Specific() && History(false) && History(true);
	} catch (...) {
		return false;
	}
}
