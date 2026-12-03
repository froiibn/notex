#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdio>
#include <limits>
namespace OriginalClock {
#include "document_clock_fixture.inc"
#include "notex_reference_document_clock.inc"
}
namespace PortClock {
#include "document_clock_fixture.inc"
#include "notex_document_clock_adapter.inc"
}
extern "C" bool notex_compare_document_clock_reference() {
	const std::array<double, 14> values{0.0, -0.0, 0.00000001, 0.000001, 0.5, 1.0, 2.5, -1.0, -2.5,
		std::numeric_limits<double>::infinity(), -std::numeric_limits<double>::infinity(),
		std::numeric_limits<double>::quiet_NaN(), 1e30, 1e-30};
	for (double initial : values) for (double minimum : {-1.0, 0.0, 1e-7}) for (double maximum : {1e-5, 1.0, 100.0}) {
		for (const size_t count : {size_t(0), size_t(1), size_t(7), size_t(8), size_t(1000), std::numeric_limits<size_t>::max()}) {
			for (double elapsed : values) {
				OriginalClock::ActionDuration original(initial, minimum, maximum);
				PortClock::ActionDuration port(initial, minimum, maximum);
				original.AddSample(count, elapsed); port.AddSample(count, elapsed);
				const double first = original.Duration(), second = port.Duration();
				if (!(std::isnan(first) && std::isnan(second)) && (first != second || std::signbit(first) != std::signbit(second))) return false;
			}
		}
	}
	for (double initial : {1e-6, 0.5, 1.0, 2.0, -1.0}) for (double allowed : {0.0, 0.1, 0.5, 1.0, 1.5, 2.5, -0.5, -1.5, 100.0}) {
		OriginalClock::ActionDuration original(initial, 0, 100);
		PortClock::ActionDuration port(initial, 0, 100);
		if (original.ActionsInAllowedTime(allowed) != port.ActionsInAllowedTime(allowed)) return false;
	}
	std::puts("PASS original adaptive action durations, smoothing/clamp/NaN/zero ordering and Windows long rounding");
	return true;
}
