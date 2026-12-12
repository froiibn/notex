// Stands in for Scintilla's ElapsedPeriod.h in the editor oracle: how much is styled and
// wrapped at a time depends on how long it took before, so both sides of a comparison
// measure with a clock that the test moves. Included before everything else.
#ifndef ELAPSEDPERIOD_H
#define ELAPSEDPERIOD_H

double NotexOracleClock() noexcept;

namespace Scintilla::Internal {

class ElapsedPeriod {
	double start;
public:
	ElapsedPeriod() noexcept : start(NotexOracleClock()) {
	}
	double Duration(bool reset=false) noexcept {
		const double now = NotexOracleClock();
		const double duration = now - start;
		if (reset)
			start = now;
		return duration;
	}
};

}

#endif
