#ifndef NOTEX_SCINTILLA_X_POSITIONS_FFI_H
#define NOTEX_SCINTILLA_X_POSITIONS_FFI_H

#include <cstddef>

using ReadXPosition = double (*)(const void *, ptrdiff_t) noexcept;

extern "C" {
float notex_x_positions_pack(double mean, int index, double position) noexcept;
int notex_x_find_before(double x, ptrdiff_t lower, ptrdiff_t upper,
	const void *context, ReadXPosition read) noexcept;
int notex_x_find_position(double x, ptrdiff_t lower, ptrdiff_t upper, bool character,
	const void *context, ReadXPosition read) noexcept;
}

#endif
