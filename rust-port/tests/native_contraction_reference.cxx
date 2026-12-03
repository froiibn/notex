// Compare Rust display-line contraction against vendored Scintilla.

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <string>
#include <vector>

#include "Position.h"
#include "ContractionState.h"
#undef CONTRACTIONSTATE_H
#define Scintilla NotexReferenceScintilla
#include "ContractionState.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;
using Sci::Line;

struct LineState {
	bool visible = true;
	bool expanded = true;
	int height = 1;
	std::string text;
};

bool SameText(const char *a, const char *b) {
	return a && b ? std::strcmp(a, b) == 0 : a == b;
}

bool Same(const Port::IContractionState &port, const Original::IContractionState &original,
	const std::vector<LineState> &dense, bool materialized) {
	const auto lines = static_cast<Line>(dense.size());
	if (port.LinesInDoc() != lines || original.LinesInDoc() != lines ||
	    port.LinesDisplayed() != original.LinesDisplayed() || port.HiddenLines() != original.HiddenLines())
		return false;
	Line displayed = 0;
	for (Line line = 0; line < lines; ++line) {
		const auto &expected = dense[line];
		if (port.GetVisible(line) != original.GetVisible(line) || port.GetVisible(line) != expected.visible ||
		    port.GetExpanded(line) != original.GetExpanded(line) || port.GetExpanded(line) != expected.expanded ||
		    port.GetHeight(line) != original.GetHeight(line) || port.GetHeight(line) != expected.height ||
		    port.ContractedNext(line) != original.ContractedNext(line) ||
		    port.DisplayFromDoc(line) != original.DisplayFromDoc(line) || port.DisplayFromDoc(line) != displayed ||
		    port.DisplayLastFromDoc(line) != original.DisplayLastFromDoc(line))
			return false;
		for (const Line subline : {Line(0), Line(1), Line(5)}) {
			if (port.DisplayFromDocSub(line, subline) != original.DisplayFromDocSub(line, subline))
				return false;
		}
		if (materialized) {
			const auto text = port.GetFoldDisplayText(line);
			if (!SameText(text, original.GetFoldDisplayText(line)) ||
			    (text ? std::string(text) : std::string()) != expected.text)
				return false;
		}
		if (expected.visible) {
			for (int subline = 0; subline < expected.height; ++subline) {
				const auto from = displayed + subline;
				if (port.DocFromDisplay(from) != line || original.DocFromDisplay(from) != line)
					return false;
			}
			displayed += expected.height;
		}
	}
	return displayed == port.LinesDisplayed() &&
	       port.DisplayFromDoc(lines) == original.DisplayFromDoc(lines) &&
	       port.DisplayFromDoc(lines + 4) == original.DisplayFromDoc(lines + 4) &&
	       port.DocFromDisplay(-1) == original.DocFromDisplay(-1) &&
	       port.DocFromDisplay(displayed + 4) == original.DocFromDisplay(displayed + 4);
}

bool CheckHistory(bool large) {
	auto port = Port::ContractionStateCreate(large);
	auto original = Original::ContractionStateCreate(large);
	std::vector<LineState> dense(1);
	bool materialized = false;
	uint32_t random = 0x42ca8917;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 9;
	};
	for (int step = 0; step < 4200; ++step) {
		const auto kind = next() % 12;
		const auto line = static_cast<Line>(next() % dense.size());
		bool equivalent = true;
		if (kind < 2 && dense.size() < 300) {
			const Line pos = (kind == 0) ? line : static_cast<Line>(dense.size());
			const Line count = next() % 5;
			port->InsertLines(pos, count);
			original->InsertLines(pos, count);
			dense.insert(dense.begin() + pos, count, LineState{});
		} else if (kind < 4 && dense.size() > 1) {
			const auto remaining = std::min(dense.size() - line, dense.size() - 1);
			const Line count = next() % (remaining + 1);
			port->DeleteLines(line, count);
			original->DeleteLines(line, count);
			dense.erase(dense.begin() + line, dense.begin() + line + count);
		} else if (kind < 6) {
			const Line end = line + static_cast<Line>(next() % (dense.size() - line));
			const bool visible = kind == 5;
			equivalent = port->SetVisible(line, end, visible) == original->SetVisible(line, end, visible);
			for (auto pos = line; pos <= end; ++pos)
				dense[pos].visible = visible;
			materialized |= !visible;
		} else if (kind == 6) {
			const bool expanded = next() % 2 == 0;
			equivalent = port->SetExpanded(line, expanded) == original->SetExpanded(line, expanded);
			dense[line].expanded = expanded;
			materialized |= !expanded;
		} else if (kind == 7) {
			const int height = 1 + next() % 6;
			equivalent = port->SetHeight(line, height) == original->SetHeight(line, height);
			dense[line].height = height;
			materialized |= height != 1;
		} else if (kind == 8) {
			const char *const labels[] = {nullptr, "", "folded", "alpha", "folded \xe2\x80\xa6"};
			const char *label = labels[next() % 5];
			equivalent = port->SetFoldDisplayText(line, label) == original->SetFoldDisplayText(line, label);
			dense[line].text = label ? label : "";
			materialized = true;
		} else if (kind == 9) {
			equivalent = port->ExpandAll() == original->ExpandAll();
			for (auto &entry : dense)
				entry.expanded = true;
		} else if (kind == 10) {
			port->ShowAll();
			original->ShowAll();
			dense.assign(dense.size(), LineState{});
			materialized = false;
		} else {
			port->Clear();
			original->Clear();
			dense.assign(1, LineState{});
			materialized = false;
		}
		if (!equivalent || !Same(*port, *original, dense, materialized)) {
			std::fprintf(stderr, "ContractionState large=%d, step %d (kind %u)\n", large, step, kind);
			return false;
		}
	}
	port->InsertLines(port->LinesInDoc(), 8);
	original->InsertLines(original->LinesInDoc(), 8);
	port->SetFoldDisplayText(4, "stable");
	original->SetFoldDisplayText(4, "stable");
	const char *const portText = port->GetFoldDisplayText(4);
	const char *const originalText = original->GetFoldDisplayText(4);
	port->InsertLines(2, 7);
	original->InsertLines(2, 7);
	return portText && originalText && SameText(portText, originalText) &&
	       portText == port->GetFoldDisplayText(11) && originalText == original->GetFoldDisplayText(11);
}

bool CheckLargeOffsets() {
	if constexpr (sizeof(Line) <= 4) {
		return true;
	} else {
		auto port = Port::ContractionStateCreate(true);
		auto original = Original::ContractionStateCreate(true);
		const auto count = static_cast<Line>(INT64_C(0x200000010));
		port->InsertLines(1, count);
		original->InsertLines(1, count);
		if (port->LinesInDoc() != original->LinesInDoc() ||
		    port->DisplayFromDoc(count) != original->DisplayFromDoc(count) ||
		    port->DocFromDisplay(count) != original->DocFromDisplay(count))
			return false;
		port->DeleteLines(1, count - 3);
		original->DeleteLines(1, count - 3);
		return port->LinesDisplayed() == original->LinesDisplayed();
	}
}

}

extern "C" bool notex_compare_contraction_reference() noexcept {
	try {
		return CheckHistory(false) && CheckHistory(true) && CheckLargeOffsets();
	} catch (...) {
		return false;
	}
}
