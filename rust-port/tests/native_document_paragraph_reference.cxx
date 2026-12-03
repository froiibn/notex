// Compare Rust paragraph navigation against the original Scintilla methods.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"

namespace NotexParagraphReference {

struct LineRange {
	Sci::Position start;
	Sci::Position end;
};

using LineAt = LineRange (*)(void *, Sci::Line) noexcept;
extern "C" Sci::Position notex_document_leading_end(const char *, size_t, const char *, size_t,
	LineRange) noexcept;
extern "C" Sci::Position notex_document_paragraph(const char *, size_t, const char *, size_t,
	Sci::Position, Sci::Line, Sci::Line, bool, void *, LineAt) noexcept;

constexpr bool IsSpaceOrTab(unsigned char byte) noexcept {
	return byte == ' ' || byte == '\t';
}

struct Text {
	std::string_view bytes;
	char CharAt(Sci::Position pos) const noexcept {
		return pos >= 0 && pos < static_cast<Sci::Position>(bytes.size()) ? bytes[pos] : 0;
	}
};

struct Document {
	Text cb;
	std::vector<LineRange> lines;
	Sci::Position LineStart(Sci::Line line) const noexcept {
		if (line < 0)
			return 0;
		return line < LinesTotal() ? lines[line].start : cb.bytes.size();
	}
	Sci::Position LineEnd(Sci::Line line) const noexcept {
		if (line < 0)
			return -1;
		return line < LinesTotal() ? lines[line].end : cb.bytes.size();
	}
	Sci::Line SciLineFromPosition(Sci::Position position) const noexcept {
		const auto next = std::upper_bound(lines.begin(), lines.end(), position,
			[](Sci::Position pos, LineRange line) { return pos < line.start; });
		return std::max<Sci::Line>(0, (next - lines.begin()) - 1);
	}
	Sci::Line LinesTotal() const noexcept { return static_cast<Sci::Line>(lines.size()); }
	Sci::Position VCHomePosition(Sci::Position) const;
	bool IsWhiteLine(Sci::Line) const;
	Sci::Position ParaUp(Sci::Position) const;
	Sci::Position ParaDown(Sci::Position) const;
};

#include "notex_reference_document_paragraph.inc"

LineRange GetLine(void *opaque, Sci::Line line) noexcept {
	const auto &document = *static_cast<const Document *>(opaque);
	return {document.LineStart(line), document.LineEnd(line)};
}

LineRange Stop(void *opaque, Sci::Line) noexcept {
	++*static_cast<int *>(opaque);
	return {-1, -1};
}

bool Compare(Document &document, size_t split, Sci::Position position, Sci::Line lineToInspect) {
	const std::string left(document.cb.bytes.substr(0, split));
	const std::string right(document.cb.bytes.substr(split));
	const auto leading = [&](LineRange line) {
		return notex_document_leading_end(left.data(), left.size(), right.data(), right.size(), line);
	};
	const Sci::Line line = document.SciLineFromPosition(position);
	const LineRange homeLine = GetLine(&document, line);
	const auto textStart = leading(homeLine);
	const auto home = textStart == position ? homeLine.start : textStart;
	const auto whiteLine = GetLine(&document, lineToInspect);
	if (home != document.VCHomePosition(position) ||
		(leading(whiteLine) >= whiteLine.end) != document.IsWhiteLine(lineToInspect))
		return false;
	for (const bool down : {false, true}) {
		const auto actual = notex_document_paragraph(left.data(), left.size(), right.data(), right.size(),
			position, line, document.LinesTotal(), down, &document, GetLine);
		if (actual != (down ? document.ParaDown(position) : document.ParaUp(position)))
			return false;
	}
	return true;
}

bool CompareAll() {
	int stopped = 0;
	if (notex_document_paragraph("x", 1, nullptr, 0, 0, 0, 1, false, &stopped, Stop) != 0 || stopped != 1)
		return false;

	uint32_t random = 0x9347c9af;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 9;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		Document document{};
		std::string bytes;
		const std::string_view endings[] = {"\n", "\r", "\r\n", "\xc2\x85", "\xe2\x80\xa8", "\xe2\x80\xa9"};
		const std::string_view content[] = {"word", "\xce\xbb", "\xe4\xb8\xad", "\xc2\xa0", "\v", "\f", std::string_view("\x00\xff", 2)};
		for (size_t line = 0; line <= sample % 38; ++line) {
			const auto start = static_cast<Sci::Position>(bytes.size());
			if (sample % 11 == 1)
				bytes.append(4097, ' ');
			for (size_t i = 0, indent = next() % 17; sample != 0 && i < indent; ++i)
				bytes += (next() % 2) ? ' ' : '\t';
			if (sample != 0 && next() % 4 == 0)
				bytes += content[next() % std::size(content)];
			document.lines.push_back({start, static_cast<Sci::Position>(bytes.size())});
			if (line != sample % 38)
				bytes += endings[next() % std::size(endings)];
		}
		document.cb.bytes = bytes;
		for (size_t gap = 0; gap < 4; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
			for (size_t query = 0; query < 32; ++query) {
				const auto chosen = next() % document.lines.size();
				const auto line = document.lines[chosen];
				const Sci::Position position = query == 0 ? 0 : query == 1 ? bytes.size() :
					query % 4 == 0 ? line.start : query % 4 == 1 ? line.end :
					static_cast<Sci::Position>(next() % (bytes.size() + 5)) - 2;
				const auto lineToInspect = static_cast<Sci::Line>(next() % (document.lines.size() + 4)) - 2;
				if (!Compare(document, split, position, lineToInspect)) {
					std::fprintf(stderr, "Paragraph navigation differed sample=%zu gap=%zu query=%zu\n", sample, gap, query);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_paragraph_reference() {
	return NotexParagraphReference::CompareAll();
}
