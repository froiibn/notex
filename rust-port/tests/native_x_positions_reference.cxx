// Compare compact position packing and hit testing with original methods.

#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <vector>

#include "Position.h"
#include "../engine/scintilla_x_positions_ffi.h"

namespace NotexXPositionsReference {

using XYPOSITION = double;
using XWidth = float;

struct XPositions {
	double characterWidthMean = 0;
	float positions[16]{};
	void SetPosition(int index, XYPOSITION position) noexcept;
};

struct Range {
	Sci::Position start;
	Sci::Position end;
};

struct LineLayout {
	std::vector<XYPOSITION> positions;
	XYPOSITION GetPosition(Sci::Position index) const noexcept { return positions[index]; }
	int FindBefore(XYPOSITION x, Range range) const noexcept;
	int FindPositionFromX(XYPOSITION x, Range range, bool charPosition) const noexcept;
};

#include "notex_reference_x_positions.inc"

}

namespace {

namespace Reference = NotexXPositionsReference;

bool SameBits(float a, float b) noexcept {
	return (std::isnan(a) && std::isnan(b)) || std::memcmp(&a, &b, sizeof a) == 0;
}

double ReadPosition(const void *context, Sci::Position index) noexcept {
	return static_cast<const Reference::LineLayout *>(context)->GetPosition(index);
}

bool Compare() {
	uint64_t random = UINT64_C(0x5fbc893f34ea86cf);
	const auto next = [&]() {
		random ^= random << 13;
		random ^= random >> 7;
		random ^= random << 17;
		return random;
	};
	constexpr double infinity = std::numeric_limits<double>::infinity();
	constexpr double nan = std::numeric_limits<double>::quiet_NaN();
	constexpr double special[] = {0, -0.0, 1, -1, 16'777'216, -16'777'216, infinity, -infinity, nan};
	Reference::XPositions original;
	for (int sample = 0; sample < 32'768; ++sample) {
		const int index = static_cast<int>(next() % 16);
		const double mean = sample % 7 == 0 ? special[next() % 9] : static_cast<double>(next() % 100'000) / 719.0;
		const double target = sample % 11 == 0 ? special[next() % 9] :
			std::ldexp(static_cast<double>(next() % 100'000), static_cast<int>(next() % 150) - 80);
		const double position = sample % 2 == 0 ? target : -target;
		original.characterWidthMean = mean;
		original.SetPosition(index, position);
		if (!SameBits(original.positions[index], notex_x_positions_pack(mean, index, position))) {
			std::fprintf(stderr, "Position packing sample %d, mean %.17g, pos %.17g\n", sample, mean, position);
			return false;
		}
	}
	Reference::LineLayout line;
	for (int sample = 0; sample < 128; ++sample) {
		line.positions.clear();
		const auto count = 1 + next() % 100;
		double position = 0;
		for (size_t index = 0; index < count; ++index) {
			position += static_cast<double>(next() % 12) / 4;
			line.positions.push_back(position);
		}
		for (int query = 0; query < 128; ++query) {
			const auto start = static_cast<Sci::Position>(next() % count);
			const auto end = start + static_cast<Sci::Position>(next() % (count - start));
			const auto hit = line.positions[next() % count];
			const double x = query < 9 ? special[query] : query % 3 == 0 ? std::nextafter(hit, infinity) :
				query % 3 == 1 ? std::nextafter(hit, -infinity) : hit;
			if (line.FindBefore(x, {start, end}) != notex_x_find_before(x, start, end, &line, ReadPosition) ||
				line.FindPositionFromX(x, {start, end}, true) != notex_x_find_position(x, start, end, true, &line, ReadPosition) ||
				line.FindPositionFromX(x, {start, end}, false) != notex_x_find_position(x, start, end, false, &line, ReadPosition)) {
				std::fprintf(stderr, "Horizontal hit test sample %d, query %d\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_x_positions_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}
