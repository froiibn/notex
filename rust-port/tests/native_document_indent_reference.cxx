// Compare original and migrated document indentation bytes and columns.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>

#include "CharacterType.h"
#include "Position.h"
#include "Sci_Position.h"

namespace NotexDocumentIndentReference {

using Scintilla::Internal::IsSpaceOrTab;

struct SplitView {
	const char *segment1;
	size_t length1;
	const char *segment2;
	size_t length;
};

struct CellBuffer {
	std::string_view text;
	std::string left;
	std::string right;
	std::vector<Sci::Position> starts{0};
	CellBuffer(std::string_view bytes, size_t gap) : text(bytes), left(text.substr(0, gap)), right(gap, '\xff') {
		right += text.substr(gap);
		for (Sci::Position pos = 0; pos < Length(); ++pos) {
			if (text[pos] == '\r' || text[pos] == '\n') {
				if (text[pos] == '\r' && CharAt(pos + 1) == '\n')
					++pos;
				starts.push_back(pos + 1);
			}
		}
	}
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(text.size()); }
	char CharAt(Sci::Position position) const noexcept {
		return position >= 0 && position < Length() ? text[position] : 0;
	}
	Sci::Position LineStart(Sci::Line line) const noexcept {
		return line < 0 ? 0 : line >= static_cast<Sci::Line>(starts.size()) ? Length() : starts[line];
	}
	SplitView AllView() const noexcept { return {left.data(), left.size(), right.data(), text.size()}; }
};

struct Storage {
	const CellBuffer &cb;
	int tabInChars;
	Storage(const CellBuffer &buffer, int width) : cb(buffer), tabInChars(width) {}
	Sci::Line LinesTotal() const noexcept { return static_cast<Sci::Line>(cb.starts.size()); }
	Sci::Position LineStart(Sci::Line line) const noexcept { return cb.LineStart(line); }
	Sci::Position Length() const noexcept { return cb.Length(); }
	Sci::Position LengthNoExcept() const noexcept { return cb.Length(); }
};

namespace Original {
struct Document : Storage {
	using Storage::Storage;
	int SCI_METHOD GetLineIndentation(Sci_Position line);
	Sci::Position GetLineIndentPosition(Sci::Line line) const noexcept;
};

#include "notex_reference_document_indent.inc"

}

namespace Ported {
struct Document : Storage {
	using Storage::Storage;
	int SCI_METHOD GetLineIndentation(Sci_Position line);
	Sci::Position GetLineIndentPosition(Sci::Line line) const noexcept;
};

#include "notex_document_indent_adapter.inc"

}

bool Compare() {
	constexpr int widths[] = {1, 3, 4, 8, 16, 31};
	uint32_t random = 0x7bdf75a9;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (int sample = 0; sample < 384; ++sample) {
		std::string bytes;
		if (sample % 19 == 1)
			bytes = std::string(8000, ' ') + "\t\t\tlong indent\r\n";
		for (int line = 0; line < sample % 21; ++line) {
			for (size_t item = 0, count = next() % 19; item < count; ++item)
				bytes += next() % 3 ? ' ' : '\t';
			if (line % 3 != 0)
				bytes += static_cast<char>(next());
			if (line % 4 != 0)
				bytes += line % 3 == 0 ? "\n" : line % 3 == 1 ? "\r\n" : "\r";
		}
		for (size_t gap = 0; gap < 7; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
			const CellBuffer buffer(bytes, split);
			for (const int width : widths) {
				Original::Document original(buffer, width);
				Ported::Document migrated(buffer, width);
				for (int query = 0; query < 8; ++query) {
					const Sci::Line line = query == 0 ? 0 : query == 1 ? -1 : query == 2 ? original.LinesTotal() :
						static_cast<Sci::Line>(next() % (original.LinesTotal() + 2));
					if (original.GetLineIndentation(line) != migrated.GetLineIndentation(line) ||
						original.GetLineIndentPosition(line) != migrated.GetLineIndentPosition(line)) {
						std::fprintf(stderr, "Document indentation differed on sample=%d gap=%zu tabWidth=%d\n", sample, gap, width);
						return false;
					}
				}
			}
		}
		const Sci::Position indent = sample < 10 ? sample - 5 : static_cast<Sci::Position>(next() % 4096);
		for (const int width : widths) {
			for (const bool spaces : {false, true}) {
				if (Original::CreateIndentation(indent, width, spaces) != Ported::CreateIndentation(indent, width, spaces)) {
					std::fprintf(stderr, "Indentation creation differed on sample=%d tabWidth=%d\n", sample, width);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_indent_reference() {
	return NotexDocumentIndentReference::Compare();
}
