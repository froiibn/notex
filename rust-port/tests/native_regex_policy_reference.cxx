// The iterator reference below is the untouched original implementation body.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iterator>
#include <limits>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>
#include "regex_policy_ffi.h"
#include "Debugging.h"

namespace NotexRegexReferenceScintilla::Internal {
class Document {
public:
	std::string text;
	mutable std::vector<ptrdiff_t> reads;
	char CharAt(ptrdiff_t position) const noexcept {
		reads.push_back(position);
		return position >= 0 && position < static_cast<ptrdiff_t>(text.size()) ? text[position] : 0;
	}
};
}
#define Scintilla NotexRegexReferenceScintilla
#define private public
#include "UTF8DocumentIterator.h"
#undef private
#include "regex_iterator_original.inc"
#undef Scintilla

namespace {
using OriginalCursor = NotexRegexReferenceScintilla::Internal::UTF8DocumentIterator;
using Text = NotexRegexReferenceScintilla::Internal::Document;
unsigned char Byte(void *opaque, ptrdiff_t position) noexcept {
	return static_cast<unsigned char>(static_cast<Text *>(opaque)->CharAt(position));
}
bool Same(const OriginalCursor &native, const NotexRegexUtf16Cursor &rust) {
	return native.m_pos == rust.position && native.m_end == rust.end &&
		native.m_character[0] == rust.characters[0] && native.m_character[1] == rust.characters[1] &&
		native.m_characterIndex == rust.index && native.m_utf8Length == rust.utf8Length && native.m_utf16Length == rust.utf16Length;
}
bool CursorCase(const std::string &input, ptrdiff_t position, ptrdiff_t end) {
	const auto defined = [&](ptrdiff_t pos) {
		const auto ch = pos >= 0 && pos < static_cast<ptrdiff_t>(input.size()) ? static_cast<unsigned char>(input[pos]) : 0;
		return ch != 0xBE && ch != 0xBF && ch != 0xFE && ch != 0xFF;
	};
	if (!defined(std::min(position,end))) return true; // Original mask-table UB: new-only below.
	Text native{input, {}}, rust{input, {}};
	OriginalCursor original(&native, position, end);
	NotexRegexUtf16Cursor cursor{position, end, {}, 0, 0, 0};
	const auto check = [&](int op) {
		if (Same(original, cursor) && native.reads == rust.reads) return true;
		std::fprintf(stderr,"cursor op=%d pos=%lld end=%lld input=",op,static_cast<long long>(position),static_cast<long long>(end));
		for (unsigned char ch : input) std::fprintf(stderr,"%02x",ch);
		std::fprintf(stderr," native=(%lld,%04x,%04x,%d,%d,%d) rust=(%lld,%04x,%04x,%d,%d,%d) reads=%zu/%zu\n",static_cast<long long>(original.m_pos),original.m_character[0],original.m_character[1],original.m_characterIndex,original.m_utf8Length,original.m_utf16Length,static_cast<long long>(cursor.position),cursor.characters[0],cursor.characters[1],cursor.index,cursor.utf8Length,cursor.utf16Length,native.reads.size(),rust.reads.size());
		return false;
	};
	notex_regex_utf16_cursor(&cursor, 0, &rust, Byte);
	if (!check(0)) return false;
	for (int count = 0; count < 24 && original.m_pos < end; ++count) {
		if (!(original.m_utf16Length == 2 && original.m_characterIndex == 0) && !defined(std::min(original.m_pos + original.m_utf8Length, end))) return true;
		native.reads.clear(); rust.reads.clear();
		++original; notex_regex_utf16_cursor(&cursor, 1, &rust, Byte);
		if (!check(1)) return false;
		OriginalCursor copied(original);
		if (!Same(copied, cursor)) return false;
	}
	for (int count = 0; count < 24 && (original.m_pos > 0 || original.m_characterIndex > 0); ++count) {
		if (!(original.m_utf16Length == 2 && original.m_characterIndex == 1)) {
			auto target = original.m_pos - 1;
			while (target > 0 && (static_cast<unsigned char>(input[target]) & 0xC0) == 0x80) --target;
			if (!defined(target)) return true;
		}
		native.reads.clear(); rust.reads.clear();
		--original; notex_regex_utf16_cursor(&cursor, 2, &rust, Byte);
		if (!check(2)) return false;
	}
	native.reads.clear(); rust.reads.clear();
	if (!defined(end + 2)) return true;
	original = end + 2; cursor.position = end + 2;
	original.readCharacter(); notex_regex_utf16_cursor(&cursor, 3, &rust, Byte);
	return check(3);
}
bool Iterators() {
	const std::vector<std::string> cases = {"", "plain ASCII\r\n", std::string("a\0b",3), "한글é😀z",
		"\x80\x81x", "\xC0\x80x", "\xED\xA0\x80", "\xF0\x9F\x98\x80", "\xF8\xBF\xBF\xBF\xBF", "\xFD\xBF\xBF\xBF\xBF\xBF", "\xE2x\x80"};
	for (const auto &text : cases) for (ptrdiff_t end = 0; end <= static_cast<ptrdiff_t>(text.size()); ++end) {
		for (ptrdiff_t position = -1; position <= end + 1; ++position) if (!CursorCase(text, position, end)) return false;
	}
	for (int first = 0; first < 254; ++first) for (int second = 0; second < 254; ++second) {
		const std::string input{static_cast<char>(first), static_cast<char>(second), 'z'};
		if (!CursorCase(input, 0, 3) || !CursorCase(input, 1, 2)) return false;
	}
	// These lead positions indexed outside the original mask table: new-only.
	Text invalid{std::string("\xBE\xBF\xFE\xFF", 4), {}};
	NotexRegexUtf16Cursor safe{0, 4, {}, 0, 0, 0};
	notex_regex_utf16_cursor(&safe, 0, &invalid, Byte);
	if (safe.characters[0] != 0xFFFD || safe.utf8Length != 1) return false;
	notex_regex_utf16_cursor(&safe, 1, &invalid, Byte);
	return safe.characters[0] == 0xFFFD && safe.utf8Length == 1;
}

struct Trace { unsigned int operation; ptrdiff_t first, last; bool operator==(const Trace &other) const { return operation == other.operation && first == other.first && last == other.last; } };
struct Engine {
	std::vector<NotexRegexRange> matches;
	std::vector<Trace> trace;
	std::string text = "a\r\nBCz";
	int failure = -1;
	int saves = 0;
};
int Query(void *opaque, unsigned int operation, ptrdiff_t first, ptrdiff_t last, NotexRegexRange *range) noexcept {
	auto &engine = *static_cast<Engine *>(opaque);
	engine.trace.push_back({operation, first, last});
	if (engine.failure >= 0 && static_cast<int>(engine.trace.size()) == engine.failure) return -1;
	switch (operation) {
	case 0:
		for (const auto match : engine.matches) if (match.start >= first && match.end <= last) { *range = match; return 1; }
		return 0;
	case 1: range->start = first >= 0 && first < static_cast<ptrdiff_t>(engine.text.size()) ? static_cast<unsigned char>(engine.text[first]) : 0; return 1;
	case 2: range->start = first + 1; return 1;
	case 3: ++engine.saves; return 1;
	default: return -1;
	}
}
struct Failed {};
int Checked(Engine &engine, unsigned int operation, ptrdiff_t first, ptrdiff_t last, NotexRegexRange &range) {
	const int result = Query(&engine, operation, first, last, &range);
	if (result < 0) throw Failed();
	return result;
}
ptrdiff_t Next(Engine &engine, ptrdiff_t position, bool skip) {
	NotexRegexRange result{};
	if (skip && (Checked(engine, 1, position, 0, result), result.start == '\r') &&
		(Checked(engine, 1, position + 1, 0, result), result.start == '\n')) return position + 2;
	Checked(engine, 2, position, 0, result);
	return std::max(result.start, position + 1);
}
bool Forward(Engine &engine, ptrdiff_t start, ptrdiff_t end, bool allowed, bool atStart, bool skip, NotexRegexRange &range) {
	ptrdiff_t next = start;
	bool found = false, valid = false;
	do {
		found = next <= end && Checked(engine, 0, next, end, range);
		if (found) {
			valid = range.end != range.start || (allowed && (atStart || range.start > start));
			if (!valid) next = Next(engine, range.start, skip);
		}
	} while (found && !valid);
	return found;
}
int Original(Engine &engine, ptrdiff_t start, ptrdiff_t end, bool backward, bool allowed, bool atStart, bool skip, NotexRegexRange &output) {
	try {
		NotexRegexRange range{};
		if (!backward) { if (!Forward(engine, start, end, allowed, atStart, skip, range)) return 0; output = range; return 1; }
		NotexRegexRange best{-1, -1};
		for (;;) {
			if (!Forward(engine, start, end, allowed, allowed, skip, range)) break;
			if (range.end > best.end && (range.end < end || range.start != range.end || atStart)) {
				best = range; Checked(engine, 3, range.start, range.end, output);
			}
			start = Next(engine, range.start, skip);
		}
		if (best.start < 0) return 0;
		output = best; return 1;
	} catch (Failed &) { return -1; }
}
bool Policies() {
	const std::array<NotexRegexRange,8> candidates{{{0,0},{0,3},{1,1},{1,5},{2,3},{3,3},{3,5},{5,5}}};
	for (unsigned int mask = 0; mask < 256; ++mask) for (int flags = 0; flags < 16; ++flags) {
		Engine model;
		for (unsigned int index = 0; index < candidates.size(); ++index) if (mask & (1u << index)) model.matches.push_back(candidates[index]);
		for (int failure : {-1, 1, 3, 5}) for (ptrdiff_t start : {0,1,3,5}) {
			auto native = model, rust = model; native.failure = rust.failure = failure;
			NotexRegexRange expected{-7,-9}, actual{-7,-9};
			const int a = Original(native, start, 5, flags&1, flags&2, flags&4, flags&8, expected);
			const int b = notex_regex_select(start, 5, flags&1, flags&2, flags&4, flags&8, &rust, Query, &actual);
			if (a != b || (a > 0 && (expected.start != actual.start || expected.end != actual.end)) || native.trace != rust.trace || native.saves != rust.saves) return false;
		}
	}
	for (uint32_t flags : {0u,0x20000000u,0x40000000u,0x80000000u,0xA0000000u,0xC0000000u,0xE0000000u}) {
		for (const bool continuation : {false,true}) for (const bool empty : {false,true}) {
			const auto style = flags & 0xE0000000u;
			const bool allowed = style != 0;
			const bool atStart = allowed && (flags & 0x80000000u || !continuation || (style == 0x40000000u && !empty));
			if (notex_regex_empty_policy(flags, continuation, empty) != (unsigned(allowed) | unsigned(atStart) << 1)) return false;
		}
	}
	return notex_regex_direction(0,0,-1) == -1 && notex_regex_direction(0,1,-1) == 1 && notex_regex_direction(1,0,1) == -1;
}
bool Continuations() {
	for (unsigned int flags = 0; flags < 256; ++flags) for (const bool same : {false,true}) {
		for (const bool modified : {false,true}) for (ptrdiff_t start : {-1,0,4}) for (ptrdiff_t length : {0,1,3}) {
			for (ptrdiff_t end : {start,start+2}) for (ptrdiff_t previous : {start,start+2}) for (ptrdiff_t changed : {start,start+1}) {
				NotexRegexContinuation rust{start,end,previous,modified}, original = rust;
				if (same) {
					if (flags & (0x20|0x40)) original.modified = true;
					else if (flags & 2) { if (changed == start && length == end-start) original.continuationEnd = start; else original.modified = true; }
					else if (flags & 1) { if (changed == start && start == previous) original.continuationEnd += length; else original.modified = true; }
				}
				notex_regex_modified(&rust,same,flags,changed,length);
				if (rust.modified != original.modified || rust.continuationEnd != original.continuationEnd || rust.position != original.position || rust.end != original.end) return false;
				for (int direction : {-1,0,1}) for (ptrdiff_t position : {start,previous}) {
					const bool expected = same && !original.modified && (direction > 0 ? position == original.continuationEnd : position == start);
					if (notex_regex_is_continuation(same,rust.modified,position,rust.position,rust.continuationEnd,direction) != expected) return false;
				}
			}
		}
	}
	const auto next = +[](void *,ptrdiff_t pos) noexcept -> ptrdiff_t { return pos + (pos == 3 ? 2 : 1); };
	for (const auto &input : std::vector<std::string>{"", "a\r\nb\rc\nd", std::string("a\0z",3)}) {
		for (ptrdiff_t pos = -1; pos <= static_cast<ptrdiff_t>(input.size()) + 1; ++pos) for (const bool skip : {false,true}) {
			Text a{input,{}}, b{input,{}};
			const auto chr = [&](ptrdiff_t p) { return static_cast<unsigned char>(a.CharAt(p)); };
			const bool expectedStart = pos == 0 || chr(pos-1) == '\n' || (chr(pos-1) == '\r' && chr(pos) != '\n');
			if (notex_regex_line_boundary(pos,input.size(),false,&b,Byte) != expectedStart || a.reads != b.reads) return false;
			a.reads.clear(); b.reads.clear();
			const bool expectedEnd = pos == static_cast<ptrdiff_t>(input.size()) || chr(pos) == '\r' || (chr(pos) == '\n' && (pos == 0 || chr(pos-1) != '\r'));
			if (notex_regex_line_boundary(pos,input.size(),true,&b,Byte) != expectedEnd || a.reads != b.reads) return false;
			a.reads.clear(); b.reads.clear();
			const ptrdiff_t expectedNext = skip && chr(pos) == '\r' && chr(pos+1) == '\n' ? pos+2 : std::max(next(nullptr,pos),pos+1);
			if (notex_regex_next_character(pos,skip,&b,Byte,next) != expectedNext || a.reads != b.reads) return false;
		}
	}
	return true;
}
}

extern "C" bool notex_compare_regex_policy_reference() {
	if (!Iterators()) { std::fputs("Regex iterator differential failed\n", stderr); return false; }
	if (!Policies()) { std::fputs("Regex range/empty/backward policy differential failed\n", stderr); return false; }
	if (!Continuations()) { std::fputs("Regex continuation/line boundary differential failed\n", stderr); return false; }
	std::puts("PASS original UTF-16 document iterator, 64516 byte pairs, callback traces, search direction/empty/backward policies and contained errors");
	return true;
}
