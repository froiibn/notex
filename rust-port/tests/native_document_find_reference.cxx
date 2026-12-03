// Compare Rust exact forward scanning over the gap with the original C++ fast path.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"

using WordCheck = int (*)(void *, Sci::Position) noexcept;
extern "C" Sci::Position notex_document_find_exact_forward(const char *left, size_t leftLength,
	const char *right, size_t rightLength, size_t start, size_t limit, const char *pattern,
	size_t patternLength, void *context, WordCheck check) noexcept;

namespace {

struct SplitView {
	const char *segment1;
	size_t length1;
	const char *segment2;
	size_t length;
	char CharAt(size_t position) const noexcept {
		return position < length1 ? segment1[position] : position < length ? segment2[position] : 0;
	}
};

#include "notex_reference_document_find_helpers.inc"

struct Filter {
	bool word;
	bool wordStart;
	std::vector<Sci::Position> visited;

	bool MatchesWordOptions(bool wholeWord, bool startOnly, Sci::Position pos, Sci::Position length) {
		if (wholeWord || startOnly)
			visited.push_back(pos);
		return (!wholeWord && !startOnly) || (wholeWord && (pos + length) % 3 == 0) || (startOnly && pos % 2 == 0);
	}

	Sci::Position Original(const SplitView &cbView, Sci::Position pos, Sci::Position limitPos, std::string_view pattern) {
		const Sci::Position lengthFind = static_cast<Sci::Position>(pattern.size());
		const Sci::Position endSearch = limitPos - lengthFind + 1;
		const char *search = pattern.data();
		const unsigned char charStartSearch = search[0];
#include "notex_reference_document_find_loop.inc"
		return -1;
	}
};

struct Context {
	Filter &filter;
	Sci::Position length;
};

int Accept(void *opaque, Sci::Position pos) noexcept {
	auto &context = *static_cast<Context *>(opaque);
	return context.filter.MatchesWordOptions(context.filter.word, context.filter.wordStart, pos, context.length);
}

int ReportFailure(void *opaque, Sci::Position) noexcept {
	++*static_cast<int *>(opaque);
	return -1;
}

bool CompareRange(std::string_view text, size_t split, size_t start, size_t limit, std::string_view pattern, int flags) {
	const std::string left(text.substr(0, split));
	std::string right(split, '\xff');
	right += text.substr(split);
	const SplitView view{left.data(), left.size(), right.data(), text.size()};
	Filter original{bool(flags & 1), bool(flags & 2), {}};
	Filter actual{original.word, original.wordStart, {}};
	Context context{actual, static_cast<Sci::Position>(pattern.size())};
	const auto expected = original.Original(view, start, limit, pattern);
	const auto found = notex_document_find_exact_forward(left.data(), left.size(), right.data() + split,
		text.size() - split, start, limit, pattern.data(), pattern.size(), &context, flags ? Accept : nullptr);
	return found == expected && actual.visited == original.visited;
}

bool Compare() {
	int failedChecks = 0;
	if (notex_document_find_exact_forward("a a", 3, nullptr, 0, 0, 3, "a", 1,
		&failedChecks, ReportFailure) != -1 || failedChecks != 1) {
		return false;
	}
	constexpr std::string_view rangeCases = "xxxxAB";
	for (size_t split = 0; split <= rangeCases.size(); ++split) {
		if (!CompareRange(rangeCases, split, 0, 5, "AB", 0) ||
			!CompareRange(rangeCases.substr(0, 5), std::min(split, size_t{5}), 0, 5, std::string_view("A\0", 2), 0)) {
			return false;
		}
	}
	uint32_t random = 0x3d2971f5;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		std::string text;
		for (size_t byte = 0; byte < sample % 223; ++byte) {
			constexpr char bytes[] = {'a', 'a', 'a', 'b', 'b', 'c', '\0', '\xff', '\x80', '\t'};
			text += bytes[next() % sizeof(bytes)];
		}
		for (size_t gap = 0; gap < 9; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? text.size() : next() % (text.size() + 1);
			for (size_t item = 0; item < 7; ++item) {
				const size_t position = next() % (text.size() + 1);
				std::string pattern = item < 2 ? "ab" : text.substr(position, item);
				if (pattern.empty())
					pattern = "a";
				const size_t start = item < 3 ? 0 : next() % (text.size() + 1);
				const size_t limit = item % 2 ? text.size() : start + next() % (text.size() + 1 - start);
				if (!CompareRange(text, split, start, limit, pattern, item % 4)) {
					std::fprintf(stderr, "Exact forward search differed at sample=%zu gap=%zu case=%zu\n", sample, gap, item);
					return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_find_reference() {
	return Compare();
}
