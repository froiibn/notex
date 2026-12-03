// Compare Scintilla's original columns and byte offsets with the Rust scan.

#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <vector>

#include "../engine/scintilla_document_columns.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

namespace NotexDocumentColumnsReference {

using namespace ::NotexReferenceScintilla::Internal;
constexpr int CpUtf8 = 65001;
using CharBytes = std::array<unsigned char, UTF8MaxBytes>;

struct CellBuffer {
	std::string_view bytes;
	std::vector<Sci::Position> starts{0};
	std::vector<Sci::Position> ends;
	explicit CellBuffer(std::string_view text) : bytes(text) {
		for (Sci::Position pos = 0; pos < Length(); ++pos) {
			if (bytes[pos] == '\r' || bytes[pos] == '\n') {
				ends.push_back(pos);
				if (bytes[pos] == '\r' && UCharAt(pos + 1) == '\n')
					++pos;
				starts.push_back(pos + 1);
			}
		}
		ends.push_back(Length());
	}
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(bytes.size()); }
	unsigned char UCharAt(Sci::Position pos) const noexcept {
		return pos >= 0 && pos < Length() ? static_cast<unsigned char>(bytes[pos]) : 0;
	}
	char CharAt(Sci::Position pos) const noexcept { return static_cast<char>(UCharAt(pos)); }
	Sci::Position LineStart(Sci::Line line) const noexcept {
		return line < 0 ? 0 : line >= static_cast<Sci::Line>(starts.size()) ? Length() : starts[line];
	}
	Sci::Position LineEnd(Sci::Line line) const noexcept {
		return line < 0 ? -1 : line >= static_cast<Sci::Line>(ends.size()) ? Length() : ends[line];
	}
	void GetCharRange(char *dest, Sci::Position start, Sci::Position length) const noexcept {
		std::memcpy(dest, bytes.data() + start, length);
	}
};

struct Document {
	CellBuffer cb;
	int dbcsCodePage;
	int tabInChars;
	Sci::Position LengthNoExcept() const noexcept { return cb.Length(); }
	Sci::Line SciLineFromPosition(Sci::Position pos) const noexcept {
		return std::upper_bound(cb.starts.begin(), cb.starts.end(), std::max<Sci::Position>(0, pos)) - cb.starts.begin() - 1;
	}
	bool IsCrLf(Sci::Position pos) const noexcept { return cb.CharAt(pos) == '\r' && cb.CharAt(pos + 1) == '\n'; }
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	bool IsDBCSDualByteAt(Sci::Position pos) const noexcept {
		return IsDBCSLeadByteNoExcept(cb.CharAt(pos)) && DBCSIsTrailByte(dbcsCodePage, cb.CharAt(pos + 1));
	}
	bool InGoodUTF8(Sci::Position pos, Sci::Position &start, Sci::Position &end) const noexcept;
	Sci::Position MovePositionOutsideChar(Sci::Position pos, Sci::Position moveDir, bool checkLineEnd) const noexcept;
	Sci::Position NextPosition(Sci::Position pos, int moveDir) const noexcept;
	Sci::Position GetColumn(Sci::Position position) const noexcept;
	Sci::Position FindColumn(Sci::Line line, Sci::Position column) const noexcept;
};

#include "notex_reference_document_columns.inc"

}

namespace {

bool Compare() {
	constexpr int pages[] = {0, 65001, 932, 936, 949, 950, 1361, 1252};
	constexpr int tabSizes[] = {1, 3, 4, 8, 16, 31};
	constexpr std::string_view utf = "\xf0\x9f\x91\x8b\tA\xce\xbb\xe6\xbc\xa2\xef\xbf\xbf\xed\xa0\x80";
	constexpr std::string_view dbcs = "\x82\xa0\t\x95\x5c\x81\x40\x84\x61\x80\xa0\x82\x81\x20";
	uint32_t random = 0xc3eabb97;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : pages) {
		for (int sample = 0; sample < 96; ++sample) {
			std::string bytes;
			if (sample) {
				bytes.assign(4087 + sample % 15, 'x');
				const auto sequence = page == 65001 ? utf : dbcs;
				for (int repeat = 0; repeat < 280; ++repeat) {
					bytes += sequence;
					if (repeat % 17 == 16)
						bytes += static_cast<char>(next());
				}
				bytes += "\r\n\n\r\tB\xf0\x9f";
			}
			const NotexDocumentColumnsReference::Document document{
				NotexDocumentColumnsReference::CellBuffer(bytes), page, tabSizes[sample % 6]};
			const Sci::Position length = document.LengthNoExcept();
			for (int point = 0; point < 24; ++point) {
				const Sci::Position position = point == 0 ? -1 : point == 1 ? length + 2 : point < 14 ?
					4086 + point : static_cast<Sci::Position>(next() % (length + 1));
				const Sci::Line line = point < 17 ? 0 : static_cast<Sci::Line>(next() % (document.cb.starts.size() + 3)) - 1;
				const Sci::Position goal = point < 4 ? point - 1 : point < 14 ? 4087 + point :
					static_cast<Sci::Position>(next() % (length + 3));
				const auto actualColumn = NotexDocumentColumns::ScanLine(document.cb, page,
					document.cb.LineStart(document.SciLineFromPosition(position)), std::min(position, length),
					length, document.tabInChars, Sci::invalidPosition);
				const auto actualPosition = NotexDocumentColumns::ScanLine(document.cb, page,
					document.cb.LineStart(line), document.cb.LineEnd(line), length, document.tabInChars,
					std::max<Sci::Position>(0, goal));
				if (actualColumn != document.GetColumn(position) || actualPosition != document.FindColumn(line, goal)) {
					std::fprintf(stderr, "Column lookup page=%d sample=%d point=%d\n", page, sample, point);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_columns_reference() {
	return Compare();
}
