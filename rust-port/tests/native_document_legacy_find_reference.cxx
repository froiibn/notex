// Compare the original legacy folded literal loops, including native character stepping and callback order.

#include <algorithm>
#include <array>
#include <cassert>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "Position.h"
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#include "../../scintilla/src/DBCS.h"
#undef Scintilla

struct FoldedMatch {
	Sci::Position position;
	Sci::Position length;
};
using Fold = size_t (*)(void *, char *, size_t, const char *, size_t) noexcept;
using WordCheck = int (*)(void *, Sci::Position, Sci::Position) noexcept;
extern "C" FoldedMatch notex_document_find_folded_legacy(const char *, size_t, const char *, size_t,
	int, Sci::Position, Sci::Position, Sci::Position, bool, const char *, size_t, size_t, void *, Fold, WordCheck) noexcept;

namespace NotexLegacyFindReference {

constexpr unsigned char MakeLowerCase(unsigned char ch) noexcept {
	return ch >= 'A' && ch <= 'Z' ? ch + ('a' - 'A') : ch;
}

struct CaseFolder {
	std::vector<std::string> visited;
	bool track = false;

	size_t Fold(char *output, size_t capacity, const char *input, size_t length) {
		if (track)
			visited.emplace_back(input, length);
		size_t used = 0;
		for (size_t index = 0; index < length;) {
			const std::string_view remaining(input + index, length - index);
			std::string_view replacement;
			size_t width = 1;
			if (remaining.substr(0, 2) == "\x82\x20") {
				replacement = "expanded";
				width = 2;
			} else if (remaining.substr(0, 2) == "\x81\x5c") {
				replacement = "xy";
				width = 2;
			} else if (remaining.substr(0, 2) == "\xc3\x9f") {
				replacement = "ss";
				width = 2;
			} else if (remaining.substr(0, 3) == "\xef\xac\x83") {
				replacement = "ffi";
				width = 3;
			} else if (remaining.substr(0, 2) == "\xc4\xb0") {
				replacement = "i\xcc\x87";
				width = 2;
			} else if (remaining.substr(0, 2) == "\xce\x9b") {
				replacement = "\xce\xbb";
				width = 2;
			} else {
				const auto byte = static_cast<unsigned char>(input[index]);
				const char value = static_cast<char>(byte >= 0xc0 && byte <= 0xde && byte != 0xd7 ? byte + 0x20 : MakeLowerCase(byte));
				if (used >= capacity)
					return 0;
				output[used++] = value;
			}
			if (replacement.size() > capacity - used)
				return 0;
			std::copy(replacement.begin(), replacement.end(), output + used);
			used += replacement.size();
			index += width;
		}
		return used;
	}
};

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
	std::vector<std::pair<Sci::Position, Sci::Position>> visited;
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
			visited.emplace_back(pos, length);
		return (!word && !wordStart) || (word && (pos + length) % 3 == 0) || (wordStart && pos % 2 == 0);
	}
	Sci::Position FindOriginal(Sci::Position pos, Sci::Position endPos, Sci::Position limitPos, bool forward,
		const std::vector<char> &searchThing, size_t lenSearch, CaseFolder *pcf, bool word, bool wordStart,
		Sci::Position *length) {
		const auto &cbView = cb;
		const int increment = forward ? 1 : -1;
		if (dbcsCodePage) {
			constexpr size_t maxBytesCharacter = 2;
			constexpr size_t maxFoldingExpansion = 4;
#include "notex_reference_legacy_find_dbcs.inc"
		} else {
			const auto endSearch = endPos;
			const auto lengthFind = static_cast<Sci::Position>(lenSearch);
#include "notex_reference_legacy_find_sbcs.inc"
		}
		return -1;
	}
};

#include "notex_reference_legacy_find_movement.inc"

struct Context {
	Document &document;
	CaseFolder &folder;
	bool word;
	bool wordStart;
};

size_t FoldCandidate(void *opaque, char *output, size_t capacity, const char *input, size_t length) noexcept {
	return static_cast<Context *>(opaque)->folder.Fold(output, capacity, input, length);
}

int Accept(void *opaque, Sci::Position pos, Sci::Position length) noexcept {
	auto &context = *static_cast<Context *>(opaque);
	return context.document.MatchesWordOptions(context.word, context.wordStart, pos, length);
}

size_t Stop(void *opaque, char *, size_t, const char *, size_t) noexcept {
	++*static_cast<int *>(opaque);
	return static_cast<size_t>(-1);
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
	const Sci::Position limit = std::max(startPos, endPos);
	const Sci::Position length = pattern.size();
	const Sci::Position end = !page && startPos <= endPos ? endPos - length + 1 : endPos;
	const bool word = mode & 1;
	const bool wordStart = mode & 2;
	CaseFolder originalFolder;
	CaseFolder migratedFolder;
	std::vector<char> folded(page ? (pattern.size() + 1) * 2 * 4 + 1 : pattern.size() + 1);
	const auto foldedLength = originalFolder.Fold(folded.data(), folded.size(), pattern.data(), pattern.size());
	if (page && foldedLength == 0)
		return false;
	const size_t searchLength = page ? foldedLength : pattern.size();
	originalFolder.track = migratedFolder.track = true;
	Sci::Position expectedLength = length;
	const auto expected = original.FindOriginal(pos, end, limit, forward, folded, searchLength,
		&originalFolder, word, wordStart, &expectedLength);
	Context context{migrated, migratedFolder, word, wordStart};
	const auto actual = notex_document_find_folded_legacy(left.data(), left.size(), right.data(), right.size(),
		page, pos, end, limit, forward, folded.data(), searchLength, folded.size(), &context,
		FoldCandidate, mode ? Accept : nullptr);
	return expected == actual.position && (expected == -1 || expectedLength == actual.length) &&
		original.visited == migrated.visited && originalFolder.visited == migratedFolder.visited;
}

bool Compare() {
	int checks = 0;
	if (notex_document_find_folded_legacy("\x82\x20", 2, nullptr, 0, 932, 0, 2, 2, true, "xy", 2, 2,
		&checks, Stop, nullptr).position != -1 || checks != 1)
		return false;
	if (notex_document_find_folded_legacy("\xc9", 1, nullptr, 0, 0, 0, 1, 1, true, "\xe9", 1, 1,
		&checks, Stop, nullptr).position != -1 || checks != 2)
		return false;

	uint32_t random = 0x7291e4ab;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (const int page : {0, 932, 936, 949, 950, 1361, 1252}) {
		for (size_t sample = 0; sample < 192; ++sample) {
			std::string bytes;
			if (sample != 0) {
				bytes = "ABC! abc?\xc9\xe9 \x82\x20\x81\x5c\xa1\xb1"
					"\x82\xa0\x82\x81\xa0\r\n\x80\xff";
				for (size_t item = 0; item < sample % 59; ++item)
					bytes += item % 9 ? static_cast<char>(next()) : '\0';
				bytes += "\x82\x81\xe9\x82\x80\x82";
			}
			for (size_t gap = 0; gap < 4; ++gap) {
				const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
				for (size_t query = 0; query < 16; ++query) {
					const Sci::Position start = query % 4 == 0 ? 0 : query % 4 == 1 ? bytes.size() :
						static_cast<Sci::Position>(next() % (bytes.size() + 3)) - 1;
					const Sci::Position end = query % 4 == 0 ? bytes.size() : query % 4 == 1 ? 0 :
						static_cast<Sci::Position>(next() % (bytes.size() + 3)) - 1;
					const size_t offset = next() % (bytes.size() + 1);
					const char *specials[] = {"ABC", "abc", "\xe9", "\x81\x5c", "\x82\x20", "expanded", "xy", "\x80"};
					std::string pattern = query < std::size(specials) ? specials[query] : bytes.substr(offset, 1 + next() % 7);
					if (pattern.empty())
						pattern = std::string(1, '\0');
					if (!CompareCase(bytes, split, page, start, end, pattern, (query / 4 + sample) % 4)) {
						std::fprintf(stderr, "Legacy folded search differed page=%d sample=%zu gap=%zu query=%zu\n", page, sample, gap, query);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_legacy_find_reference() {
	return NotexLegacyFindReference::Compare();
}
