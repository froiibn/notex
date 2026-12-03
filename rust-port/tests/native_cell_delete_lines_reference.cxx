// Compare original and migrated CellBuffer deletion line removals.

#include <algorithm>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "ScintillaTypes.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla

namespace NotexCellDeleteLinesReference {

using Scintilla::LineEndType;
using namespace NotexReferenceScintilla::Internal;

#include "notex_cell_delete_lines_declarations.inc"

struct Buffer {
	std::string_view text;
	unsigned char ValueAt(Sci::Position position) const noexcept {
		return position >= 0 && static_cast<size_t>(position) < text.size() ? static_cast<unsigned char>(text[position]) : 0;
	}
};

struct SplitView {
	const char *segment1;
	size_t length1;
	const char *segment2;
	size_t length;
};

struct CellBuffer {
	Buffer substance;
	std::string left;
	std::string right;
	LineEndType utf8LineEnds;
	std::vector<Sci::Line> removed;
	size_t throwAt;
	CellBuffer(std::string_view text, size_t gap, bool unicode, size_t failure) :
		substance{text}, left(text.substr(0, gap)), right(gap, '\xff'),
		utf8LineEnds(unicode ? LineEndType::Unicode : LineEndType::Default), throwAt(failure) {
		right += text.substr(gap);
	}
	SplitView AllView() const noexcept { return {left.data(), left.size(), right.data(), substance.text.size()}; }
	void RemoveLine(Sci::Line line) {
		if (removed.size() == throwAt)
			throw std::runtime_error("injected line deletion failure");
		removed.push_back(line);
	}

	template <bool ported>
	void Run(Sci::Position position, Sci::Position deleteLength, bool ignoreNL) {
		const Sci::Line lineRemove = 4;
		if constexpr (ported) {
#include "notex_cell_delete_lines_adapter.inc"
		} else {
			unsigned char chNext = substance.ValueAt(position);
#include "notex_reference_cell_delete_lines.inc"
		}
	}
};

template <bool ported>
bool Run(CellBuffer &cells, Sci::Position position, Sci::Position length, bool ignoreNL) {
	try {
		cells.Run<ported>(position, length, ignoreNL);
		return false;
	} catch (const std::runtime_error &error) {
		return std::string_view(error.what()) == "injected line deletion failure";
	}
}

bool CompareCase(std::string_view text, size_t gap, Sci::Position start, Sci::Position length,
	bool unicode, bool ignoreNL, size_t failure = static_cast<size_t>(-1)) {
	CellBuffer original(text, gap, unicode, failure);
	CellBuffer migrated(text, gap, unicode, failure);
	const bool originalThrew = Run<false>(original, start, length, ignoreNL);
	const bool migratedThrew = Run<true>(migrated, start, length, ignoreNL);
	return originalThrew == migratedThrew && original.removed == migrated.removed;
}

bool Compare() {
	constexpr std::string_view sequences[] = {"\r\n", "\r", "\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9",
		"\xe2\x80", "\x85", "\xa8", "\xc2", "x", std::string_view("\0", 1)};
	uint32_t random = 0x73a1cc95;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string text;
		if (sample % 23 == 1)
			text = std::string(300, '\n') + "\r\n\xc2\x85\xe2\x80\xa8";
		for (size_t item = 0; item < sample % 77; ++item) {
			if (item % 4)
				text += sequences[next() % (sizeof(sequences) / sizeof(sequences[0]))];
			else
				text += static_cast<char>(next());
		}
		for (size_t gap = 0; gap < 8; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? text.size() : next() % (text.size() + 1);
			for (size_t range = 0; range < 10; ++range) {
				const size_t start = range == 0 ? 0 : next() % (text.size() + 1);
				const size_t length = range == 0 ? text.size() : range < 3 ? std::min(text.size() - start, range) :
					next() % (text.size() - start + 1);
				for (const bool unicode : {false, true}) {
					for (const bool ignoreNL : {false, true}) {
						if (!CompareCase(text, split, start, length, unicode, ignoreNL)) {
							std::fprintf(stderr, "Deletion line replay differed on sample=%zu gap=%zu range=%zu\n", sample, gap, range);
							return false;
						}
					}
				}
			}
		}
	}
	const std::string longer = std::string(300, '\n') + "\r\n\xe2\x80\xa8\xc2\x85";
	for (const size_t failure : {0u, 1u, 2u, 128u, 255u, 299u, 300u, 302u}) {
		if (!CompareCase(longer, 302, 0, longer.size(), true, true, failure))
			return false;
	}
	return true;
}

}

extern "C" bool notex_compare_cell_delete_lines_reference() {
	return NotexCellDeleteLinesReference::Compare();
}
