#pragma once
#include <cstddef>
extern "C" {
struct NotexLastChildControlFrame {
	ptrdiff_t input, output, lastLine, maxLine, levelStart, child, budget, need;
	unsigned stage;
};
unsigned notex_document_last_child_control(NotexLastChildControlFrame *, ptrdiff_t, ptrdiff_t) noexcept;
}
