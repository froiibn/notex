// Compare full original and migrated CellBuffer line-vector replay, including exceptions.

#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#include "ScintillaTypes.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla

namespace NotexCellLineEndResetReference {

using Scintilla::LineEndType;

enum class Operation { Init, Allocate, InsertText, InsertLine, Patch };

struct Event {
	Operation op;
	Sci::Line line;
	Sci::Position position;
	bool atLineStart;
	bool operator==(const Event &other) const noexcept {
		return op == other.op && line == other.line && position == other.position && atLineStart == other.atLineStart;
	}
};

struct Vector {
	std::vector<Event> events;
	size_t throwAt;
	explicit Vector(size_t failure) : throwAt(failure) {}
	void Record(Event event) {
		if (events.size() == throwAt)
			throw std::runtime_error("injected line replay failure");
		events.push_back(event);
	}
	Sci::Line Lines() const noexcept { return 42; }
	void Init() { Record({Operation::Init, 0, 0, false}); }
	void AllocateLines(Sci::Line lines) { Record({Operation::Allocate, lines, 0, false}); }
	void InsertText(Sci::Line line, Sci::Position length) { Record({Operation::InsertText, line, length, false}); }
	void SetLineStart(Sci::Line line, Sci::Position position) { Record({Operation::Patch, line, position, false}); }
};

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

struct Storage {
	Buffer substance;
	std::string left;
	std::string right;
	LineEndType utf8LineEnds;
	Vector vector;
	Vector *plv = &vector;
	Storage(std::string_view text, size_t split, bool unicode, size_t failure) :
		substance{text}, left(text.substr(0, split)), right(split, '\xff'),
		utf8LineEnds(unicode ? LineEndType::Unicode : LineEndType::Default), vector(failure) {
		right += text.substr(split);
	}
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(substance.text.size()); }
	SplitView AllView() const noexcept { return {left.data(), left.size(), right.data(), substance.text.size()}; }
	void InsertLine(Sci::Line line, Sci::Position position, bool atLineStart) {
		plv->Record({Operation::InsertLine, line, position, atLineStart});
	}
};

namespace Original {

using NotexReferenceScintilla::Internal::UTF8IsMultibyteLineEnd;

struct CellBuffer : Storage {
	using Storage::Storage;
	void ResetLineEnds();
};

#include "notex_reference_cell_line_end_reset.inc"

}

namespace Ported {

struct CellBuffer : Storage {
	using Storage::Storage;
	void ResetLineEnds();
};

#include "notex_reference_cell_line_end_reset_adapter.inc"

}

template <typename CellBuffer>
bool Run(CellBuffer &cells) {
	try {
		cells.ResetLineEnds();
		return false;
	} catch (const std::runtime_error &error) {
		return std::string_view(error.what()) == "injected line replay failure";
	}
}

bool CompareCase(std::string_view text, size_t split, bool unicode, size_t failure = static_cast<size_t>(-1)) {
	Original::CellBuffer original(text, split, unicode, failure);
	Ported::CellBuffer migrated(text, split, unicode, failure);
	const bool originalThrew = Run(original);
	const bool migratedThrew = Run(migrated);
	return originalThrew == migratedThrew && original.vector.events == migrated.vector.events;
}

bool Compare() {
	constexpr std::string_view samples[] = {"\r\n", "\r\r\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9",
		"\xef\xbf\xbf", "\xf0\x9f\x91\x8b", "\xe2\x80", "\x85", "x", std::string_view("\0", 1)};
	uint32_t random = 0xa3b7207e;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		std::string text;
		if (sample % 31 == 1) {
			text = std::string(255, '\n') + "\r\n\xe2\x80\xa8";
		}
		for (size_t item = 0; item < sample % 111; ++item) {
			if (item % 3)
				text += samples[next() % (sizeof(samples) / sizeof(samples[0]))];
			else
				text += static_cast<char>(next());
		}
		for (size_t gap = 0; gap < 9; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? text.size() : next() % (text.size() + 1);
			for (const bool unicode : {false, true}) {
				if (!CompareCase(text, split, unicode)) {
					std::fprintf(stderr, "Line-vector replay differed on sample=%zu gap=%zu Unicode=%d\n", sample, gap, unicode);
					return false;
				}
			}
		}
	}
	const std::string longer = std::string(255, '\n') + "\r\n\xe2\x80\xa8" + std::string(263, '\r');
	for (const size_t failure : {0u, 1u, 2u, 3u, 256u, 258u, 259u, 517u}) {
		if (!CompareCase(longer, 256, true, failure))
			return false;
	}
	return true;
}

}

extern "C" bool notex_compare_cell_line_end_reset_reference() {
	return NotexCellLineEndResetReference::Compare();
}
