#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include "Position.h"

struct BraceInput {
	std::array<unsigned char, 64> bytes{}, styles{}, trail{};
	Sci::Position length = 0, styled = 0;
	int page = 0;
	unsigned char minimum = 0;
};
struct BraceEvent {
	unsigned int op; Sci::Position position; int direction;
	bool operator==(const BraceEvent &other) const { return op == other.op && position == other.position && direction == other.direction; }
};
constexpr int CpUtf8 = 65001;
template<class T, class... Args> constexpr bool AnyOf(T value, Args... args) noexcept { return ((value == args) || ...); }
constexpr bool IsEOLCharacter(int value) noexcept { return value == '\r' || value == '\n'; }
namespace OriginalBrace {
#include "document_brace_fixture.inc"
#include "notex_reference_document_brace.inc"
}
namespace PortBrace {
#include "document_brace_fixture.inc"
#include "notex_document_brace_adapter.inc"
}

extern "C" bool notex_compare_document_brace_reference() {
	uint32_t random = 0xEB70932;
	const auto next = [&]() { random = random * 1664525u + 1013904223u; return random; };
	constexpr unsigned char bytes[] = {'(', ')', '[', ']', '{', '}', '<', '>', 'a', 0, '\r', '\n', 0x81, 0xA0, 0xFF};
	for (int sample = 0; sample < 12000; ++sample) {
		BraceInput input;
		input.length = next() % 64;
		input.styled = static_cast<int>(next() % 70) - 3;
		input.page = std::array<int, 5>{0, 65001, 932, 949, 950}[next() % 5];
		input.minimum = std::array<unsigned char, 6>{0, 1, 0x40, 0x41, 0x80, 0xFF}[next() % 6];
		for (Sci::Position index = 0; index < input.length; ++index) {
			input.bytes[index] = bytes[next() % std::size(bytes)];
			input.styles[index] = static_cast<unsigned char>(next() % 4);
			input.trail[index] = static_cast<unsigned char>(next() % 2);
		}
		const auto same = [](const auto &first, const auto &second) {
			return first.used == second.used && std::equal(first.trace.begin(), first.trace.begin() + first.used, second.trace.begin());
		};
		for (int offset = -2; offset <= input.length + 1; ++offset) {
			for (const bool useStart : {false, true}) {
				OriginalBrace::Document original(input); PortBrace::Document port(input);
				const auto start = static_cast<Sci::Position>(next() % 70) - 3;
				if (original.BraceMatch(offset, 0, start, useStart) != port.BraceMatch(offset, 0, start, useStart) || !same(original, port)) {
					std::fprintf(stderr, "Brace mismatch sample=%d offset=%d\n", sample, offset); return false;
				}
			}
			for (const bool single : {false, true}) for (const int direction : {-3, 0, 2}) {
				OriginalBrace::Document original(input); PortBrace::Document port(input);
				if (original.ExtendStyleRange(offset, direction, single) != port.ExtendStyleRange(offset, direction, single) || !same(original, port)) {
					std::fprintf(stderr, "Style traversal mismatch sample=%d offset=%d\n", sample, offset); return false;
				}
			}
		}
	}
	std::puts("PASS original Document brace/style traversal, 12000 byte/style/DBCS scenarios and exact accessor order");
	return true;
}
