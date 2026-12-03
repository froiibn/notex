// Compare the original boundary-aware literal loop, including native character stepping.

#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

using WordCheck = int (*)(void *, Sci::Position) noexcept;
extern "C" Sci::Position notex_document_find_at_boundaries(const char *, size_t, const char *, size_t,
	int, Sci::Position, Sci::Position, Sci::Position, bool, const char *, size_t, void *, WordCheck) noexcept;

namespace NotexBoundaryFindReference {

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
	std::vector<Sci::Position> visited;
	Sci::Position LengthNoExcept() const noexcept { return cb.Length(); }
	bool IsCrLf(Sci::Position pos) const noexcept { return cb.CharAt(pos) == '\r' && cb.CharAt(pos + 1) == '\n'; }
	bool IsDBCSLeadByteNoExcept(char byte) const noexcept { return DBCSIsLeadByte(dbcsCodePage, byte); }
	bool IsDBCSDualByteAt(Sci::Position pos) const noexcept {
		return IsDBCSLeadByteNoExcept(cb.CharAt(pos)) && DBCSIsTrailByte(dbcsCodePage, cb.CharAt(pos + 1));
	}
	bool InGoodUTF8(Sci::Position pos, Sci::Position &start, Sci::Position &end) const noexcept;
	Sci::Position MovePositionOutsideChar(Sci::Position pos, Sci::Position moveDir, bool checkLineEnd) const noexcept;
	Sci::Position NextPosition(Sci::Position pos, int moveDir) const noexcept;
	bool NextCharacter(Sci::Position &pos, int moveDir) const noexcept;
	bool MatchesWordOptions(bool word, bool wordStart, Sci::Position pos, Sci::Position length) {
		if (word || wordStart)
			visited.push_back(pos);
		return (!word && !wordStart) || (word && (pos + length) % 3 == 0) || (wordStart && pos % 2 == 0);
	}
	Sci::Position FindOriginal(Sci::Position pos, Sci::Position endSearch, Sci::Position limitPos, bool forward,
		std::string_view pattern, bool word, bool wordStart) {
		const auto &cbView = cb;
		const Sci::Position lengthFind = pattern.size();
		const int increment = forward ? 1 : -1;
		const char *search = pattern.data();
		const unsigned char charStartSearch = search[0];
#include "notex_reference_boundary_find_loop.inc"
		return -1;
	}
};

#include "notex_reference_boundary_find_movement.inc"

struct Context {
	Document &document;
	bool word;
	bool wordStart;
	Sci::Position length;
};

int Accept(void *opaque, Sci::Position pos) noexcept {
	auto &context = *static_cast<Context *>(opaque);
	return context.document.MatchesWordOptions(context.word, context.wordStart, pos, context.length);
}

int Stop(void *opaque, Sci::Position) noexcept {
	++*static_cast<int *>(opaque);
	return -1;
}

bool CompareCase(std::string_view bytes, size_t gap, int page, Sci::Position minPos, Sci::Position maxPos,
	std::string_view pattern, int mode) {
	const std::string left(bytes.substr(0, gap));
	const std::string right(bytes.substr(gap));
	Document original{{bytes}, page, {}};
	Document migrated{{bytes}, page, {}};
	const bool forward = minPos <= maxPos;
	const int increment = forward ? 1 : -1;
	const Sci::Position startPos = original.MovePositionOutsideChar(minPos, increment, false);
	const Sci::Position endPos = original.MovePositionOutsideChar(maxPos, increment, false);
	const Sci::Position pos = forward ? startPos : original.NextPosition(startPos, -1);
	const Sci::Position length = pattern.size();
	const Sci::Position endSearch = startPos <= endPos ? endPos - length + 1 : endPos;
	const Sci::Position limit = std::max(startPos, endPos);
	const bool word = mode & 1;
	const bool wordStart = mode & 2;
	const auto expected = original.FindOriginal(pos, endSearch, limit, forward, pattern, word, wordStart);
	Context context{migrated, word, wordStart, length};
	const auto actual = notex_document_find_at_boundaries(left.data(), left.size(), right.data(), right.size(),
		page, pos, endSearch, limit, forward, pattern.data(), pattern.size(), &context, mode ? Accept : nullptr);
	return expected == actual && original.visited == migrated.visited;
}

bool Compare() {
	int checks = 0;
	if (notex_document_find_at_boundaries("a a", 3, nullptr, 0, 0, 2, 0, 3, false, "a", 1, &checks, Stop) != -1 || checks != 1)
		return false;

	constexpr int pages[] = {0, 65001, 932, 936, 949, 950, 1361, 1252};
	uint32_t random = 0x26e98f61;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : pages) {
		for (size_t sample = 0; sample < 192; ++sample) {
			std::string bytes;
			if (sample % 31 == 1)
				bytes = std::string(101, '\x82') + "\xa0\x40\x81\x5c";
			if (sample != 0) {
				bytes += "A\xce\xbb\xf0\x9f\x91\x8b\xef\xbf\xbf\xed\xa0\x80\x82\xa0\r\n";
				for (size_t item = 0; item < sample % 59; ++item)
					bytes += item % 9 ? static_cast<char>(next()) : '\0';
				bytes += "\xf0\x9f\xe2\x82\x80";
			}
			for (size_t gap = 0; gap < 4; ++gap) {
				const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
				for (size_t query = 0; query < 12; ++query) {
					const Sci::Position start = query == 0 ? 0 : query == 1 ? bytes.size() :
						static_cast<Sci::Position>(next() % (bytes.size() + 3)) - 1;
					const Sci::Position end = query == 0 ? bytes.size() : query == 1 ? 0 :
						static_cast<Sci::Position>(next() % (bytes.size() + 3)) - 1;
					const size_t offset = next() % (bytes.size() + 1);
					std::string pattern = query < 2 ? "\x80" : bytes.substr(offset, 1 + next() % 7);
					if (pattern.empty())
						pattern = std::string(1, '\0');
					if (!CompareCase(bytes, split, page, start, end, pattern, query % 4)) {
						std::fprintf(stderr, "Boundary-aware search differed page=%d sample=%zu gap=%zu query=%zu\n", page, sample, gap, query);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_boundary_find_reference() {
	return NotexBoundaryFindReference::Compare();
}
