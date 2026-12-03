#pragma once
#include <cstddef>
extern "C" {
struct NotexSparseControlFrame {
	size_t index, low, cursor, limit;
	ptrdiff_t position, otherPosition;
	bool flag, changed;
	unsigned stage;
};
unsigned notex_sparse_control(NotexSparseControlFrame *, unsigned, size_t, size_t, ptrdiff_t, ptrdiff_t) noexcept;
}
