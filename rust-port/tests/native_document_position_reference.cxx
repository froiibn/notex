// Compare exact original Scintilla document position rules.
#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

using Sci_Position = Sci::Position;
#define SCI_METHOD

namespace NotexDocumentPositionReference {

struct SplitView {
	const char *left;
	size_t leftLength;
	const char *right;
	size_t rightLength;
};

extern "C" bool notex_document_in_good_utf8(SplitView, Sci::Position, Sci::Position *, Sci::Position *) noexcept;
extern "C" Sci::Position notex_document_next_position(SplitView, int, Sci::Position, int) noexcept;
extern "C" Sci::Position notex_document_position_outside_char(SplitView, int, Sci::Position, Sci::Position, bool) noexcept;
extern "C" Sci::Position notex_document_position_relative(SplitView, int, Sci::Position, Sci::Position, bool) noexcept;

using namespace ::NotexReferenceScintilla::Internal;
constexpr int CpUtf8 = 65001;
using CharBytes = std::array<unsigned char, UTF8MaxBytes>;

struct CellBuffer {
	std::string_view bytes;
	Sci::Position Length() const noexcept { return static_cast<Sci::Position>(bytes.size()); }
	unsigned char UCharAt(Sci::Position position) const noexcept {
		return position >= 0 && position < Length() ? static_cast<unsigned char>(bytes[position]) : 0;
	}
	char CharAt(Sci::Position position) const noexcept { return static_cast<char>(UCharAt(position)); }
};

struct Document {
	CellBuffer cb;
	int dbcsCodePage;
	Sci::Position LengthNoExcept() const noexcept { return cb.Length(); }
	bool IsCrLf(Sci::Position pos) const noexcept { return cb.CharAt(pos) == '\r' && cb.CharAt(pos + 1) == '\n'; }
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	bool IsDBCSDualByteAt(Sci::Position pos) const noexcept {
		return IsDBCSLeadByteNoExcept(cb.CharAt(pos)) && DBCSIsTrailByte(dbcsCodePage, cb.CharAt(pos + 1));
	}
	bool InGoodUTF8(Sci::Position pos, Sci::Position &start, Sci::Position &end) const noexcept;
	Sci::Position MovePositionOutsideChar(Sci::Position pos, Sci::Position moveDir, bool checkLineEnd) const noexcept;
	Sci::Position NextPosition(Sci::Position pos, int moveDir) const noexcept;
	Sci::Position Length() const noexcept { return LengthNoExcept(); }
	Sci_Position GetRelativePosition(Sci_Position positionStart, Sci_Position characterOffset) const;
	Sci::Position GetRelativePositionUTF16(Sci::Position positionStart, Sci::Position characterOffset) const noexcept;
};

#include "notex_reference_document_position.inc"

bool Compare(const Document &document, SplitView view, Sci::Position position,
	int direction, bool checkLineEnd, Sci::Position offset) {
	Sci::Position originalStart = -91;
	Sci::Position originalEnd = -92;
	Sci::Position actualStart = originalStart;
	Sci::Position actualEnd = originalEnd;
	const auto originalGood = document.InGoodUTF8(position, originalStart, originalEnd);
	const auto actualGood = notex_document_in_good_utf8(view, position, &actualStart, &actualEnd);
	if (originalGood != actualGood || originalStart != actualStart || originalEnd != actualEnd)
		return false;
	return document.NextPosition(position, direction) ==
			notex_document_next_position(view, document.dbcsCodePage, position, direction) &&
		document.MovePositionOutsideChar(position, direction, checkLineEnd) ==
			notex_document_position_outside_char(view, document.dbcsCodePage, position, direction, checkLineEnd) &&
		document.GetRelativePosition(position, offset) ==
			notex_document_position_relative(view, document.dbcsCodePage, position, offset, false) &&
		document.GetRelativePositionUTF16(position, offset) ==
			notex_document_position_relative(view, document.dbcsCodePage, position, offset, true);
}

bool CompareAll() {
	uint32_t random = 0x36fe8713;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 7;
	};
	for (const int page : {0,65001,932,936,949,950,1361,1252}) {
		for (size_t sample = 0; sample < 192; ++sample) {
			std::string bytes;
			if (sample != 0) {
				bytes = "ASCII\r\n\xce\xbb\xe4\xb8\xad\xf0\x9f\x91\x8b\xef\xbf\xbf"
					"\xed\xa0\x80\x80\xfe";
				bytes += '\0';
				bytes += "\x82\x20\x81\x5c\x82\xa0\x82\x81\xa0";
				if (sample % 9 == 1)
					bytes.append(117, '\x82');
				for (size_t index = 0; index < sample % 43; ++index)
					bytes += static_cast<char>(next());
				bytes += "\r\n\xc0\xaf\xf0\x9f\xe2\x82\x80";
			}
			const Document document{{bytes}, page};
			for (size_t gap = 0; gap < 4; ++gap) {
				const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
				const std::string left = bytes.substr(0, split);
				const std::string right = bytes.substr(split);
				const SplitView view{left.data(), left.size(), right.data(), right.size()};
				for (size_t query = 0; query < 32; ++query) {
					const auto position = query == 0 ? 0 : query == 1 ? document.Length() :
						query == 2 ? -3 : query == 3 ? document.Length() + 4 :
						static_cast<Sci::Position>(next() % (bytes.size() + 7)) - 3;
					const int directions[] = {-4, 0, 5};
					const int direction = directions[next() % std::size(directions)];
					const Sci::Position offset = query % 7 == 0 ? 0 : static_cast<Sci::Position>(next() % 43) - 21;
					if (!Compare(document, view, position, direction, query % 2 == 0, offset)) {
						std::fprintf(stderr, "Document positions differ page=%d sample=%zu gap=%zu query=%zu\n", page, sample, gap, query);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_position_reference() {
	return NotexDocumentPositionReference::CompareAll();
}
